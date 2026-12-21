use cpal::{
    traits::{DeviceTrait, HostTrait},
    DeviceDirection, HostId,
};

use super::{alsa_card, Capabilities, Device, Host};

/// Query on a worker. Even capability probes may block on a busy driver.
pub fn discover() -> Vec<Host> {
    cpal::available_hosts().into_iter().map(scan).collect()
}

fn scan(id: HostId) -> Host {
    let mut snapshot = Host::new(id.name(), Vec::new());
    match cpal::host_from_id(id).and_then(|host| host.devices()) {
        Err(error) => snapshot
            .warnings
            .push(format!("Cannot list {} devices: {error}", id.name())),
        Ok(devices) => {
            for device in devices {
                match describe(&device) {
                    Ok(device) => snapshot.devices.push(device),
                    Err(error) => snapshot.warnings.push(error),
                }
            }
        }
    }
    snapshot
}

fn describe(device: &cpal::Device) -> Result<Device, String> {
    let id = device
        .id()
        .map_err(|e| format!("Cannot identify device: {e}"))?;
    let description = device
        .description()
        .map_err(|e| format!("Cannot describe {id}: {e}"))?;

    let (input, output) = probe(id.host().name(), id.id(), || {
        // A WASAPI render device may allow loopback recording. Only query its
        // playback formats, even if a future CPAL release exposes loopback formats.
        let input = match description.direction() {
            DeviceDirection::Output => Ok(Vec::new()),
            _ => device
                .supported_input_configs()
                .map(Iterator::collect)
                .map_err(|e| e.to_string()),
        };
        let output = match description.direction() {
            DeviceDirection::Input => Ok(Vec::new()),
            _ => device
                .supported_output_configs()
                .map(Iterator::collect)
                .map_err(|e| e.to_string()),
        };

        (input, output)
    });

    Ok(Device {
        id: id.id().to_owned(),
        name: description.name().to_owned(),
        interface: description.interface_type(),
        input,
        output,
    })
}

fn probe(
    host: &str,
    id: &str,
    query: impl FnOnce() -> (Capabilities, Capabilities),
) -> (Capabilities, Capabilities) {
    // CPAL opens a PCM to query formats. Some plugins leak descriptors on
    // failed opens and can prevent later hardware access in this process.
    if host == "ALSA" && alsa_card(id).is_err() {
        let skipped = Err("Choose direct ALSA hardware (hw)".into());
        return (skipped.clone(), skipped);
    }
    query()
}

#[cfg(test)]
mod tests {
    use super::*;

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
