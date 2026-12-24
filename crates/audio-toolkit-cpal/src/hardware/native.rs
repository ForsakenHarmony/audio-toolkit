use std::{collections::HashMap, time::Duration};

use cpal::{
    traits::{DeviceTrait, HostTrait},
    SampleFormat, StreamConfig,
};

use super::{operation, Callbacks, Failure};
use crate::{
    devices::{self, Device, Host},
    sample::InputSample,
};
use audio_toolkit_measurement::{DuplexConfig, DuplexInfo, StreamInfo};

/// Retain the handles whose capabilities were checked. Never resolve a
/// display name or fall back to a newly selected system default.
pub(super) fn resolve(
    config: &DuplexConfig,
) -> Result<(Host, HashMap<String, cpal::Device>), Failure> {
    let host_id = devices::host_ids()
        .find(|id| id.name() == config.host)
        .ok_or(Failure::Host)?;
    let devices = cpal::host_from_id(host_id)
        .and_then(|host| host.devices())
        .map_err(|e| Failure::Native("enumerate devices", e))?;
    let mut snapshot = Host::new(host_id.name(), vec![]);
    let mut handles = HashMap::new();
    let identified = devices.map(|device| device.id().map(|id| (id, device)));
    for (id, device) in identified_devices(identified)? {
        let input = id.id() == config.input_device;
        let output = id.id() == config.output_device;
        if !input && !output {
            continue;
        }
        // Never probe indirect ALSA plugins, even for caller-supplied IDs.
        if config.host == "ALSA" {
            devices::alsa_card(id.id())?;
        }
        let description = device
            .description()
            .map_err(|e| description_error(config, id.id(), e))?;
        let inputs = if input {
            devices::input_layouts(&device, description.direction())
                .map_err(|e| Failure::Native(operation::LIST_INPUT_MODES, e))?
        } else {
            vec![]
        };
        let outputs = if output {
            devices::output_layouts(&device, description.direction())
                .map_err(|e| Failure::Native(operation::LIST_OUTPUT_MODES, e))?
        } else {
            vec![]
        };
        snapshot.devices.push(Device::from_description(
            &id,
            &description,
            Ok(inputs),
            Ok(outputs),
        ));
        handles.insert(id.id().to_owned(), device);
    }
    Ok((snapshot, handles))
}

pub(super) fn description_error(config: &DuplexConfig, id: &str, error: cpal::Error) -> Failure {
    let operation = match (id == config.input_device, id == config.output_device) {
        (true, false) => operation::DESCRIBE_INPUT,
        (false, true) => operation::DESCRIBE_OUTPUT,
        _ => "describe device",
    };
    Failure::Native(operation, error)
}

// An unrelated device may disappear during enumeration. A single usable ID
// lets route selection proceed, but a failed scan must retain its cause.
fn identified_devices<T>(
    mut devices: impl Iterator<Item = Result<T, cpal::Error>>,
) -> Result<impl Iterator<Item = T>, Failure> {
    let first = match devices.next() {
        None => None,
        Some(Ok(device)) => Some(device),
        Some(Err(error)) => Some(
            devices
                .find_map(Result::ok)
                .ok_or(Failure::Native("identify devices", error))?,
        ),
    };
    Ok(first.into_iter().chain(devices.flatten()))
}

// CoreAudio reports the current channel count for every advertised rate.
// Building the streams can change the nominal rate and with it the channel
// count. Recheck both directions on the shared device before either plays.
pub(super) fn verify_core_audio(device: &cpal::Device, info: &DuplexInfo) -> Result<(), Failure> {
    let input = |e| Failure::Native(operation::RECHECK_INPUT, e);
    let output = |e| Failure::Native(operation::RECHECK_OUTPUT, e);
    if !core_audio_matches(
        &info.input,
        device.default_input_config().map_err(input)?.sample_rate(),
        device.supported_input_configs().map_err(input)?,
    ) || !core_audio_matches(
        &info.output,
        device
            .default_output_config()
            .map_err(output)?
            .sample_rate(),
        device.supported_output_configs().map_err(output)?,
    ) {
        return Err(Failure::RouteChanged);
    }
    Ok(())
}

pub(super) fn core_audio_matches(
    selected: &StreamInfo,
    active_rate: u32,
    mut layouts: impl Iterator<Item = cpal::SupportedStreamConfigRange>,
) -> bool {
    // The default stream format can describe only one stream. CPAL sums
    // channels across all buffers when it queries the supported layouts.
    active_rate == selected.rate_hz
        && layouts.any(|layout| {
            layout.channels() == selected.channels
                && layout.try_with_sample_rate(active_rate).is_some()
        })
}

pub(super) fn open(
    device: &cpal::Device,
    config: StreamConfig,
    format: SampleFormat,
    callbacks: Callbacks,
) -> Result<cpal::Stream, Failure> {
    use SampleFormat::*;
    match format {
        I8 => build::<i8>(device, config, callbacks),
        I16 => build::<i16>(device, config, callbacks),
        I24 => build::<cpal::I24>(device, config, callbacks),
        I32 => build::<i32>(device, config, callbacks),
        I64 => build::<i64>(device, config, callbacks),
        U8 => build::<u8>(device, config, callbacks),
        U16 => build::<u16>(device, config, callbacks),
        U24 => build::<cpal::U24>(device, config, callbacks),
        U32 => build::<u32>(device, config, callbacks),
        U64 => build::<u64>(device, config, callbacks),
        F32 => build::<f32>(device, config, callbacks),
        F64 => build::<f64>(device, config, callbacks),
        _ => Err(Failure::Format(format)),
    }
}

fn build<T>(
    device: &cpal::Device,
    config: StreamConfig,
    callbacks: Callbacks,
) -> Result<cpal::Stream, Failure>
where
    T: cpal::SizedSample + InputSample + cpal::FromSample<f32>,
{
    let timeout = Some(Duration::from_secs(1));
    match callbacks {
        Callbacks::Input(mut input) => {
            let on_error = input.error_callback();
            device
                .build_input_stream(
                    config,
                    move |data: &[T], info| input.capture(data, info.timestamp()),
                    on_error,
                    timeout,
                )
                .map_err(|e| Failure::Native(operation::OPEN_INPUT, e))
        }
        Callbacks::Output(mut output) => {
            let on_error = output.error_callback();
            device
                .build_output_stream(
                    config,
                    move |data: &mut [T], info| output.render(data, info.timestamp()),
                    on_error,
                    timeout,
                )
                .map_err(|e| Failure::Native(operation::OPEN_OUTPUT, e))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpal::ErrorKind;

    #[test]
    fn failed_identification_retains_the_first_cause() {
        let results: [Result<(), cpal::Error>; 2] = [
            Err(ErrorKind::DeviceNotAvailable.into()),
            Err(ErrorKind::DeviceBusy.into()),
        ];

        let failure = identified_devices(results.into_iter()).err().unwrap();

        assert!(matches!(failure, Failure::Native("identify devices", error)
            if error.kind() == ErrorKind::DeviceNotAvailable));
    }

    #[test]
    fn unrelated_id_failures_do_not_hide_available_devices_or_duplicates() {
        let results = [
            Err(ErrorKind::DeviceNotAvailable.into()),
            Ok("input"),
            Err(ErrorKind::DeviceBusy.into()),
            Ok("output"),
            Ok("output"),
        ];

        let devices = identified_devices(results.into_iter())
            .unwrap()
            .collect::<Vec<_>>();

        assert_eq!(devices, ["input", "output", "output"]);
    }

    #[test]
    fn an_empty_scan_has_no_identification_error() {
        let results = std::iter::empty::<Result<(), cpal::Error>>();

        let devices = identified_devices(results).unwrap();

        assert_eq!(devices.count(), 0);
    }
}
