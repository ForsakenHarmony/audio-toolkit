mod buffers;
mod native;

use crate::{
    devices::{Host, RouteError},
    DuplexBackend, DuplexConfig, DuplexInfo, DuplexStream, InputBlock, PrepareError,
    RequiredChannels, StreamInfo,
};
use cpal::{
    traits::StreamTrait, BufferSize, SampleFormat, StreamConfig, SupportedBufferSize,
    SupportedStreamConfig,
};

use thiserror::Error;

#[derive(Debug, Error)]
#[error("{failure} ({configuration})")]
pub struct CpalError {
    pub configuration: String,
    #[source]
    pub failure: Failure,
}

#[derive(Clone, Debug, Error)]
pub enum Failure {
    #[error("resolve host: unavailable")]
    Host,
    #[error("recheck route: {0}")]
    Route(#[from] RouteError),
    #[error("verify that the CoreAudio UID identifies a physical interface")]
    Unverified,
    #[error("{0}: {1}")]
    Native(&'static str, #[source] cpal::Error),
    #[error("unsupported PCM format {0}")]
    Format(SampleFormat),
    #[error("unsupported {0} buffer size of {1} frames")]
    Buffer(&'static str, u32),
    #[error("incomplete {0} frame or block")]
    ShortTransfer(&'static str),
    #[error("input overrun")]
    Overrun,
    #[error("output underrun")]
    Underrun,
    #[error("output queue full")]
    OutputFull,
    #[error("timed out waiting for {0}")]
    Timeout(&'static str),
}

#[cfg(test)]
mod tests;

/// Resolve and open only explicitly selected hardware, on the capture worker.
#[derive(Default)]
pub struct CpalBackend {
    verified_uid: Option<String>,
}

impl CpalBackend {
    /// Use only after independently checking that this CoreAudio device is
    /// physical. Some hosts supply a UID but no interface type.
    pub fn with_verified_core_audio_uid(uid: String) -> Self {
        Self {
            verified_uid: Some(uid),
        }
    }
}

fn describe_request(config: &DuplexConfig, required: RequiredChannels) -> String {
    format!(
        "{} at {} Hz, input {} through channel index {}, output {} through channel index {}",
        config.host,
        config.rate_hz,
        config.input_device,
        required.highest_input,
        config.output_device,
        required.highest_output
    )
}

impl DuplexBackend for CpalBackend {
    type Error = CpalError;
    type Stream = CpalStream;

    fn prepare(
        &mut self,
        config: &DuplexConfig,
        required: RequiredChannels,
    ) -> Result<CpalStream, PrepareError<CpalError>> {
        let (host, handles) = native::resolve(config).map_err(|failure| {
            PrepareError::Backend(CpalError {
                configuration: describe_request(config, required),
                failure,
            })
        })?;
        self.open(
            &host,
            config,
            required,
            |index, config, format, callbacks| {
                native::open(&handles[index], config, format, callbacks)
            },
        )
        .map_err(PrepareError::Backend)
    }
}

enum Callbacks {
    Input(buffers::Input),
    Output(buffers::Output),
}

impl CpalBackend {
    fn open<S: StreamTrait + 'static>(
        &self,
        host: &Host,
        config: &DuplexConfig,
        required: RequiredChannels,
        mut open: impl FnMut(usize, StreamConfig, SampleFormat, Callbacks) -> Result<S, Failure>,
    ) -> Result<CpalStream, CpalError> {
        let mut configuration = describe_request(config, required);
        let mut prepare = || {
            let route = host.route(
                &config.input_device,
                &config.output_device,
                config.rate_hz,
                required,
            )?;
            if route.check_physical_routing
                && self.verified_uid.as_ref() != Some(&config.input_device)
            {
                return Err(Failure::Unverified);
            }

            // Route selection already established that each ID is unique.
            let index = |id: &str| {
                host.devices
                    .iter()
                    .position(|device| device.id == id)
                    .unwrap()
            };
            let input_index = index(&config.input_device);
            let output_index = index(&config.output_device);
            let input = layout(&route.input, &host.devices[input_index].name, "input")?;
            let output = layout(&route.output, &host.devices[output_index].name, "output")?;
            configuration.push_str(&format!(
                ", input {} {}ch {} frames, output {} {}ch {} frames",
                input.info.format,
                input.config.channels,
                input.period,
                output.info.format,
                output.config.channels,
                output.period
            ));

            // Cover at least a coordinator block plus callback scheduling jitter.
            let prefill = 1024
                .max(2 * input.period.max(output.period) as usize)
                .max(config.rate_hz as usize / 100);
            let max_channels = input.config.channels.max(output.config.channels) as usize;
            if prefill > 1_048_576 / max_channels {
                return Err(Failure::Buffer("prefill", prefill as u32));
            }
            let (worker, capture, playback) = buffers::buffers(
                input.config.channels.into(),
                output.config.channels.into(),
                prefill,
            );

            let adc = open(
                input_index,
                input.config,
                route.input.sample_format(),
                Callbacks::Input(capture),
            )?;
            let dac = open(
                output_index,
                output.config,
                route.output.sample_format(),
                Callbacks::Output(playback),
            )?;
            input.verify(&adc, "input")?;
            output.verify(&dac, "output")?;

            Ok(CpalStream {
                info: DuplexInfo {
                    input: input.info,
                    output: output.info,
                    minimum_round_trip_frames: Some(prefill),
                },
                configuration: configuration.clone(),
                output: Box::new(dac),
                input: Box::new(adc),
                worker,
                started: false,
            })
        };
        prepare().map_err(|failure| CpalError {
            configuration,
            failure,
        })
    }
}

struct Layout {
    config: StreamConfig,
    period: u32,
    info: StreamInfo,
}

fn layout(
    config: &SupportedStreamConfig,
    name: &str,
    direction: &'static str,
) -> Result<Layout, Failure> {
    let SupportedBufferSize::Range { min, max } = *config.buffer_size() else {
        return Err(Failure::Buffer(direction, 0));
    };
    let period = 256_u32.clamp(min, max);
    if period > 8192 {
        return Err(Failure::Buffer(direction, period));
    }
    Ok(Layout {
        config: StreamConfig {
            buffer_size: BufferSize::Fixed(period),
            ..config.config()
        },
        period,
        info: StreamInfo {
            device_description: name.into(),
            rate_hz: config.sample_rate(),
            channels: config.channels(),
            format: config.sample_format().to_string(),
            buffer_frames: Some(period),
            first_sample_time: None,
        },
    })
}

impl Layout {
    fn verify(&self, stream: &impl StreamTrait, direction: &'static str) -> Result<(), Failure> {
        let actual = stream
            .buffer_size()
            .map_err(|e| Failure::Native("query buffer size", e))?;
        if actual != self.period {
            return Err(Failure::Buffer(direction, actual));
        }
        Ok(())
    }
}

pub struct CpalStream {
    output: Box<dyn StreamTrait>,
    input: Box<dyn StreamTrait>,
    worker: buffers::Worker,
    info: DuplexInfo,
    configuration: String,
    started: bool,
}

impl CpalStream {
    fn transfer(&mut self, output: &[f32], input: &mut InputBlock<'_>) -> Result<usize, Failure> {
        let inputs = usize::from(self.info.input.channels);
        let outputs = usize::from(self.info.output.channels);
        let frames = output.len() / outputs;
        if frames == 0
            || !output.len().is_multiple_of(outputs)
            || input.samples.len() != frames * inputs
            || input.full_scale.len() != inputs
        {
            return Err(Failure::ShortTransfer("duplex"));
        }
        self.worker.send(output)?;
        if !self.started {
            self.input
                .play()
                .map_err(|e| Failure::Native("start input", e))?;
            self.output
                .play()
                .map_err(|e| Failure::Native("start output", e))?;
            self.started = true;
        }
        self.worker.receive(input)?;
        self.update_times();
        Ok(frames)
    }

    fn update_times(&mut self) {
        self.info.input.first_sample_time = self.worker.status.capture.get().copied();
        self.info.output.first_sample_time = self.worker.status.playback.get().copied();
    }

    fn error(&self, failure: Failure) -> CpalError {
        CpalError {
            configuration: self.configuration.clone(),
            failure,
        }
    }
}

impl DuplexStream for CpalStream {
    type Error = CpalError;
    fn streams(&self) -> &DuplexInfo {
        &self.info
    }

    fn exchange(&mut self, output: &[f32], input: &mut InputBlock<'_>) -> Result<usize, CpalError> {
        self.transfer(output, input).map_err(|e| self.error(e))
    }

    fn drain(&mut self) -> Result<(), CpalError> {
        self.worker.drain().map_err(|e| self.error(e))?;
        self.update_times();
        Ok(())
    }
}
