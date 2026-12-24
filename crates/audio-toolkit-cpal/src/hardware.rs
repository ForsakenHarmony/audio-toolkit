mod buffers;
mod native;

use crate::devices::{period, Host, Route, RouteError};
use audio_toolkit_measurement::{
    CaptureControl, DuplexBackend, DuplexConfig, DuplexInfo, DuplexStream, InputBlock,
    PrepareError, RequiredChannels, StreamInfo, Sweep,
};
use cpal::{traits::StreamTrait, BufferSize, SampleFormat, StreamConfig, SupportedStreamConfig};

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
    #[error("verify native byte order for both selected ALSA PCM formats before opening streams")]
    ByteOrder,
    #[error("select the WASAPI route again after a device or configuration change")]
    WasapiRoute,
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
    #[error("recording window cannot cover the remaining sweep playback")]
    LatePlayback,
    #[error("capture stopped while waiting for audio")]
    Stopped,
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
    verified: Option<Verification>,
}

enum Verification {
    CoreAudioUid(String),
    NativeEndianAlsa(Route),
    Wasapi(Route),
}

impl CpalBackend {
    /// Use only after independently checking that this CoreAudio device is
    /// physical. Some hosts supply a UID but no interface type.
    pub fn with_verified_core_audio_uid(uid: String) -> Self {
        Self {
            verified: Some(Verification::CoreAudioUid(uid)),
        }
    }

    /// Use only after independently verifying native byte order on both
    /// hardware PCMs for this route. CPAL 0.18.2 does not report byte order.
    /// Discard this confirmation when devices change or are rescanned.
    pub fn with_verified_native_endian_alsa(route: Route) -> Self {
        Self {
            verified: Some(Verification::NativeEndianAlsa(route)),
        }
    }

    /// Pin the route returned by Host::route at device selection. Preparation
    /// must find the same interface, connection and layouts before opening I/O.
    pub fn with_wasapi_route(route: Route) -> Self {
        Self {
            verified: Some(Verification::Wasapi(route)),
        }
    }

    fn verify_route(&self, route: &Route) -> Result<(), Failure> {
        match (&self.verified, route.config.host.as_str()) {
            (Some(Verification::Wasapi(selected)), "WASAPI") if selected == route => Ok(()),
            (Some(Verification::Wasapi(_)), _) | (_, "WASAPI") => Err(Failure::WasapiRoute),
            (Some(Verification::NativeEndianAlsa(verified)), "ALSA") if verified == route => Ok(()),
            (_, "ALSA") => Err(Failure::ByteOrder),
            (Some(Verification::CoreAudioUid(uid)), "CoreAudio")
                if uid == &route.config.input_device =>
            {
                Ok(())
            }
            _ if route.check_physical_routing => Err(Failure::Unverified),
            _ => Ok(()),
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
        self.open(&host, config, required, |id, config, format, callbacks| {
            native::open(&handles[id], config, format, callbacks)
        })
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
        mut open: impl FnMut(&str, StreamConfig, SampleFormat, Callbacks) -> Result<S, Failure>,
    ) -> Result<CpalStream, CpalError> {
        let mut configuration = describe_request(config, required);
        let mut prepare = || {
            let route = host.route(
                &config.input_device,
                &config.output_device,
                config.rate_hz,
                required,
            )?;
            let input_device = host.device(&config.input_device, "Input")?;
            let output_device = host.device(&config.output_device, "Output")?;
            let input = layout(&route.input, &input_device.name, "input")?;
            let output = layout(&route.output, &output_device.name, "output")?;
            configuration.push_str(&format!(
                ", input {} {}ch {} frames, output {} {}ch {} frames",
                input.info.format,
                input.config.channels,
                input.period,
                output.info.format,
                output.config.channels,
                output.period
            ));

            self.verify_route(&route)?;

            // Cover at least a coordinator block plus callback scheduling jitter.
            let prefill = 1024
                .max(2 * input.period.max(output.period) as usize)
                .max((config.rate_hz as usize).div_ceil(100));
            let max_channels = input.config.channels.max(output.config.channels) as usize;
            if prefill > 1_048_576 / max_channels {
                return Err(Failure::Buffer("prefill", prefill as u32));
            }
            let (worker, capture, playback) = buffers::buffers(
                input.config.channels.into(),
                output.config.channels.into(),
                prefill,
                config.rate_hz,
                matches!(config.host.as_str(), "CoreAudio" | "WASAPI"),
            );

            let adc = open(
                &input_device.id,
                input.config,
                route.input.sample_format(),
                Callbacks::Input(capture),
            )?;
            let dac = open(
                &output_device.id,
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
    let period = period(config).ok_or(Failure::Buffer(direction, 0))?;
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
        let frames = self
            .info
            .block_frames(output, input)
            .filter(|n| *n > 0)
            .ok_or(Failure::ShortTransfer("duplex"))?;

        self.worker.send(output)?;
        if !self.started {
            // Warm up the output device in silence. Starting input first can
            // fill the queues while a slow driver is starting playback.
            self.output
                .play()
                .map_err(|e| Failure::Native("start output", e))?;
            self.worker.wait_for_output_start()?;
            self.input
                .play()
                .map_err(|e| Failure::Native("start input", e))?;
            self.started = true;
        }
        self.worker.receive(input)?;
        self.update_times();
        Ok(frames)
    }

    fn update_times(&mut self) {
        self.info.input.first_sample_time = self
            .worker
            .status
            .capture
            .get()
            .map(|t| t.duration_since(cpal::StreamInstant::ZERO));
        if let Some(start) = self.worker.status.playback.get() {
            self.info.output.first_sample_time =
                Some(start.timestamp.duration_since(cpal::StreamInstant::ZERO));
            // Driver predictions can overestimate latency. Only count frames
            // already acquired before playback and the queued silence.
            self.info.minimum_round_trip_frames =
                Some(self.worker.prefill.saturating_add(start.captured_frames));
        }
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

    fn drain_output(&mut self) -> Result<(), CpalError> {
        self.worker.drain_output().map_err(|e| self.error(e))
    }

    fn configure_sweep(&mut self, sweep: Sweep, control: &CaptureControl) {
        self.worker
            .configure(sweep.frames(), sweep.tail_frames(), control);
    }
}
