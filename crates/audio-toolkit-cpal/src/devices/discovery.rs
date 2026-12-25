use std::{io, thread};

use cpal::{
    traits::{DeviceTrait, HostTrait},
    DeviceDirection, HostId,
};
use futures_channel::oneshot;

use super::{alsa::CardRegistrations, alsa_card, Capabilities, Device, Host};

/// Return a snapshot without running any driver calls on the caller's executor.
/// Dropping the future stops waiting, but cannot interrupt a driver call.
pub async fn discover() -> io::Result<Vec<Host>> {
    on_worker(|| host_ids().map(scan).collect()).await
}

pub(crate) fn host_ids() -> impl Iterator<Item = HostId> {
    // CPAL caches the first PipeWire socket lookup in available_hosts().
    // Try the native host on every rescan, including after server startup.
    #[cfg(target_os = "linux")]
    let hosts = [HostId::Alsa, HostId::PipeWire];
    #[cfg(not(target_os = "linux"))]
    let hosts = cpal::available_hosts();
    hosts.into_iter()
}

async fn on_worker(query: impl FnOnce() -> Vec<Host> + Send + 'static) -> io::Result<Vec<Host>> {
    let (send, receive) = oneshot::channel();
    // Keep even the destruction of CPAL handles on the worker. Never join it on drop.
    thread::Builder::new()
        .name("audio-device-discovery".into())
        .spawn(move || {
            let _ = send.send(query());
        })?;

    receive
        .await
        .map_err(|_| io::Error::other("Audio device discovery stopped unexpectedly"))
}

fn scan(id: HostId) -> Host {
    let mut snapshot = Host::new(id.name(), Vec::new());
    let registrations =
        matches!(id.name(), "ALSA" | "PipeWire").then(CardRegistrations::before_scan);
    match cpal::host_from_id(id).and_then(|host| host.devices()) {
        Err(error) => snapshot
            .warnings
            .push(format!("Cannot list {} devices: {error}", id.name())),
        Ok(devices) => {
            for device in devices {
                match describe(&device, registrations.as_ref()) {
                    Ok(device) => snapshot.devices.push(device),
                    Err(error) => snapshot.warnings.push(error),
                }
            }
        }
    }
    snapshot
}

fn describe(
    device: &cpal::Device,
    registrations: Option<&CardRegistrations>,
) -> Result<Device, String> {
    let id = device
        .id()
        .map_err(|e| format!("Cannot identify device: {e}"))?;
    let description = device
        .description()
        .map_err(|e| format!("Cannot describe {id}: {e}"))?;

    let (input, output) = probe(id.host().name(), id.id(), || {
        let input = input_layouts(device, description.direction());
        let output = output_layouts(device, description.direction());
        (input, output)
    });

    let device = Device::from_description(&id, &description, input, output);
    if registrations.is_some_and(|before| match &device.pipewire {
        Some(node) => !before.matches_card(&node.card_id, device.alsa),
        None => !before.matches(&device.id, device.alsa),
    }) {
        return Err(format!(
            "{id} changed during discovery. Choose Rescan in Audio setup."
        ));
    }
    Ok(device)
}

// CPAL 0.18.2 lists exact rates, including PipeWire graph rates and
// WASAPI playback rates that could require conversion. Intersect those
// lists with the node or mix rate on every scan and before opening I/O.
#[cfg(any(windows, target_os = "linux", test))]
pub(super) fn reported_rate_layouts(
    rate: u32,
    layouts: impl Iterator<Item = cpal::SupportedStreamConfigRange>,
) -> Vec<cpal::SupportedStreamConfigRange> {
    layouts
        .filter(|layout| layout.min_sample_rate() == rate && layout.max_sample_rate() == rate)
        .collect()
}

#[cfg(any(target_os = "linux", test))]
fn pipewire_layouts(
    rate: u32,
    layouts: impl Iterator<Item = cpal::SupportedStreamConfigRange>,
) -> Capabilities {
    // CPAL can report zero for both the node and its sole layout when
    // neither the node nor the server supplies a rate.
    if rate == 0 {
        return Err(cpal::Error::with_message(
            cpal::ErrorKind::UnsupportedConfig,
            "PipeWire reported no sample rate. Check the graph rate, then rescan.",
        ));
    }

    let mut allowed = std::collections::BTreeSet::new();
    let matching = reported_rate_layouts(
        rate,
        layouts.inspect(|layout| {
            allowed.insert(layout.min_sample_rate());
        }),
    );
    if !matching.is_empty() {
        return Ok(matching);
    }

    let reason = if allowed.is_empty() {
        "PipeWire reported no allowed rates".to_owned()
    } else {
        let rates = allowed
            .into_iter()
            .map(|hz| hz.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        format!("Node reports {rate} Hz. PipeWire allows {rates} Hz")
    };
    Err(cpal::Error::with_message(
        cpal::ErrorKind::UnsupportedConfig,
        format!("{reason}. Match the graph and interface rates, then rescan."),
    ))
}

pub(crate) fn input_layouts(device: &cpal::Device, direction: DeviceDirection) -> Capabilities {
    // A WASAPI render device may allow loopback recording. Only query its
    // playback formats, even if a future CPAL release exposes loopback formats.
    match direction {
        DeviceDirection::Output => Ok(Vec::new()),
        #[cfg(target_os = "linux")]
        _ if matches!(device.as_inner(), cpal::platform::DeviceInner::PipeWire(_)) => {
            pipewire_layouts(
                device.default_input_config()?.sample_rate(),
                device.supported_input_configs()?,
            )
        }
        _ => device.supported_input_configs().map(Iterator::collect),
    }
}

pub(crate) fn output_layouts(device: &cpal::Device, direction: DeviceDirection) -> Capabilities {
    match direction {
        DeviceDirection::Input => Ok(Vec::new()),
        #[cfg(target_os = "linux")]
        _ if matches!(device.as_inner(), cpal::platform::DeviceInner::PipeWire(_)) => {
            pipewire_layouts(
                device.default_output_config()?.sample_rate(),
                device.supported_output_configs()?,
            )
        }
        #[cfg(windows)]
        DeviceDirection::Output
            if matches!(device.as_inner(), cpal::platform::DeviceInner::Wasapi(_)) =>
        {
            let rate = device.default_output_config()?.sample_rate();
            Ok(reported_rate_layouts(
                rate,
                device.supported_output_configs()?,
            ))
        }
        _ => device.supported_output_configs().map(Iterator::collect),
    }
}

fn probe(
    host: &str,
    id: &str,
    query: impl FnOnce() -> (Capabilities, Capabilities),
) -> (Capabilities, Capabilities) {
    // CPAL opens a PCM to query formats. Some plugins leak descriptors on
    // failed opens and can prevent later hardware access in this process.
    if host == "ALSA" && alsa_card(id).is_err() {
        let skipped = Err(cpal::Error::with_message(
            cpal::ErrorKind::UnsupportedOperation,
            "Choose direct ALSA hardware (hw)",
        ));
        return (skipped.clone(), skipped);
    }
    query()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        future::Future,
        sync::mpsc,
        task::{Context, Waker},
        time::Duration,
    };

    #[test]
    fn missing_pipewire_metadata_cannot_make_zero_a_supported_rate() {
        let layout = cpal::SupportedStreamConfigRange::new(
            2,
            0,
            0,
            cpal::SupportedBufferSize::Unknown,
            cpal::SampleFormat::F32,
        );

        let error = pipewire_layouts(0, std::iter::once(layout)).unwrap_err();

        assert_eq!(error.kind(), cpal::ErrorKind::UnsupportedConfig);
        assert!(error.to_string().contains("no sample rate"));
    }

    #[test]
    fn conflicting_pipewire_rates_explain_why_the_node_is_unavailable() {
        let allowed = [48_000, 48_000, 96_000].into_iter().map(|hz| {
            cpal::SupportedStreamConfigRange::new(
                2,
                hz,
                hz,
                cpal::SupportedBufferSize::Unknown,
                cpal::SampleFormat::F32,
            )
        });

        let error = pipewire_layouts(44_100, allowed).unwrap_err();

        assert_eq!(error.kind(), cpal::ErrorKind::UnsupportedConfig);
        assert!(error.to_string().contains("44100 Hz"));
        assert!(error.to_string().contains("48000, 96000 Hz"));
    }

    #[test]
    fn a_stalled_driver_does_not_block_polling_or_dropping_discovery() {
        let (started, worker) = mpsc::channel();
        let (release, stalled) = mpsc::channel();
        let timeout = Duration::from_secs(5);
        let mut discovery = Box::pin(on_worker(move || {
            started.send(thread::current().id()).unwrap();
            let _ = stalled.recv_timeout(timeout);
            Vec::new()
        }));

        let poll = discovery
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()));
        let worker_id = worker.recv_timeout(timeout).unwrap();
        drop(discovery);

        assert!(poll.is_pending());
        assert_ne!(worker_id, thread::current().id());
        release.send(()).expect("worker should still be waiting");
    }

    #[test]
    fn discovery_queries_direct_hardware_and_other_hosts() {
        let layout = cpal::SupportedStreamConfigRange::new(
            2,
            44_100,
            48_000,
            cpal::SupportedBufferSize::Range { min: 32, max: 512 },
            cpal::SampleFormat::F32,
        );
        for (host, id) in [
            ("ALSA", "hw:CARD=PCH,DEV=0"),
            ("ALSA", "hw:CARD=1,DEV=2"),
            ("CoreAudio", "default"),
        ] {
            let (input, output) = probe(host, id, || (Ok(vec![layout]), Ok(vec![])));

            assert_eq!(input.unwrap(), [layout]);
            assert!(output.unwrap().is_empty());
        }
    }

    #[test]
    fn listing_alsa_plugins_never_opens_them_to_query_formats() {
        for id in ["default", "pipewire", "equal", "plughw:CARD=PCH,DEV=0"] {
            let (input, output) = probe("ALSA", id, || panic!("opened {id}"));

            assert!(input.is_err());
            assert!(output.is_err());
        }
    }
}
