use std::{collections::HashMap, time::Duration};

use cpal::{
    traits::{DeviceTrait, HostTrait},
    SampleFormat, StreamConfig, StreamInstant,
};

use super::{Callbacks, Failure};
use crate::{
    devices::{self, Device, Host},
    DuplexConfig, InputSample,
};

/// Retain the handles whose capabilities were checked. Never resolve a
/// display name or fall back to a newly selected system default.
pub(super) fn resolve(
    config: &DuplexConfig,
) -> Result<(Host, HashMap<String, cpal::Device>), Failure> {
    let host_id = cpal::available_hosts()
        .into_iter()
        .find(|id| id.name() == config.host)
        .ok_or(Failure::Host)?;
    let devices = cpal::host_from_id(host_id)
        .and_then(|host| host.devices())
        .map_err(|e| Failure::Native("enumerate devices", e))?;
    let mut snapshot = Host::new(host_id.name(), vec![]);
    let mut handles = HashMap::new();
    for device in devices {
        // An unrelated device can disappear during enumeration. A missing
        // selected ID will still fail the route check below.
        let Ok(id) = device.id() else { continue };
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
            .map_err(|e| Failure::Native("describe device", e))?;
        let inputs = if input {
            devices::input_layouts(&device, description.direction())
                .map_err(|e| Failure::Native("query input layouts", e))?
        } else {
            vec![]
        };
        let outputs = if output {
            devices::output_layouts(&device, description.direction())
                .map_err(|e| Failure::Native("query output layouts", e))?
        } else {
            vec![]
        };
        snapshot.devices.push(Device {
            id: id.id().to_owned(),
            name: description.name().to_owned(),
            interface: description.interface_type(),
            input: Ok(inputs),
            output: Ok(outputs),
        });
        handles.insert(id.id().to_owned(), device);
    }
    Ok((snapshot, handles))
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
            let status = input.status.clone();
            device
                .build_input_stream(
                    config,
                    move |data: &[T], info| {
                        input.capture(
                            data,
                            info.timestamp().capture.duration_since(StreamInstant::ZERO),
                        )
                    },
                    move |e| status.fail(Failure::Native("record input", e)),
                    timeout,
                )
                .map_err(|e| Failure::Native("open input", e))
        }
        Callbacks::Output(mut output) => {
            let status = output.status.clone();
            device
                .build_output_stream(
                    config,
                    move |data: &mut [T], info| {
                        output.render(
                            data,
                            info.timestamp()
                                .playback
                                .duration_since(StreamInstant::ZERO),
                        )
                    },
                    move |e| status.fail(Failure::Native("play output", e)),
                    timeout,
                )
                .map_err(|e| Failure::Native("open output", e))
        }
    }
}
