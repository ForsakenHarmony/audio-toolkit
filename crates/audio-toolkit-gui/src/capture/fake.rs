#[cfg(test)]
mod fixtures;
#[cfg(test)]
pub(super) use fixtures::cable_failure;
#[cfg(test)]
pub use fixtures::{on_fake_stream_close, FakeInput};

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use audio_toolkit_measurement::{
    CaptureError, Channel, DuplexBackend, DuplexConfig, DuplexInfo, DuplexStream, FakeBackend,
    FakeConnection, FakeError, FakeStream, InputBlock, PrepareError, RequiredChannels,
    SweepCapture, SweepCaptureSettings, SweepRecording,
};

use super::Setup;

impl Setup {
    pub const FAKE_HOST: &str = "Fake audio";
    pub const DELAY_MS: u32 = 10;
    pub const INPUTS: &[&str] = &["Input 1", "Input 2"];
    pub const OUTPUTS: &[&str] = &["Output 1", "Output 2"];
    pub const DEVICES: [(&str, &[f32]); 2] =
        [("Filtered return", &[0.6, 0.25, -0.1]), ("Loopback", &[1.])];
    fn settings(self, index: usize) -> SweepCaptureSettings {
        let (device, _) = Self::DEVICES[index];
        let channel = |names: &[&str], index: u16| Channel {
            description: names[usize::from(index)].into(),
            index,
        };
        SweepCaptureSettings {
            stream: DuplexConfig {
                host: Self::FAKE_HOST.into(),
                input_device: device.into(),
                output_device: device.into(),
                rate_hz: self.rate_hz,
            },
            inputs: vec![channel(Self::INPUTS, self.input)],
            output: channel(Self::OUTPUTS, self.output),
            sweep: self.sweep,
        }
    }

    pub(super) fn capture_failure(self, error: CaptureError<FakeError>) -> super::Failure {
        let super::Devices::Fake(index) = self.devices else {
            unreachable!("fake job requires fake devices")
        };
        let context = super::report::route_summary(
            Self::DEVICES[index].0,
            self.rate_hz,
            self.output,
            self.input,
        );
        super::Failure::from_capture(error, &context, None, |cause| {
            let (summary, operation) = match cause {
                FakeError::BlockSize => ("Invalid audio block size", "Stream audio"),
                FakeError::DelayTooLong => ("Delay buffer limit exceeded", "Prepare sweep"),
            };
            super::Report {
                summary: summary.into(),
                details: format!("{operation} · {context}\n{cause}"),
            }
        })
    }

    pub(super) fn job(self, index: usize) -> Job {
        let settings = self.settings(index);
        let connection = FakeConnection {
            output: settings.output.index,
            input: settings.inputs[0].index,
            delay_frames: (settings.stream.rate_hz * Self::DELAY_MS / 1000) as usize,
            impulse: Self::DEVICES[index].1.to_vec(),
        };
        let backend = FakeBackend {
            config: settings.stream.clone(),
            input_channels: Self::INPUTS.len() as u16,
            output_channels: Self::OUTPUTS.len() as u16,
            connections: vec![connection],
        };

        Job {
            capture: SweepCapture::new(settings),
            backend,
            #[cfg(test)]
            input: FakeInput::default(),
        }
    }
}

pub struct Job {
    pub(super) capture: SweepCapture,
    backend: FakeBackend,
    #[cfg(test)]
    input: FakeInput,
}

impl Job {
    pub fn run(
        self,
        wait: impl Fn(Duration) + Copy,
    ) -> Result<Arc<SweepRecording>, CaptureError<FakeError>> {
        self.capture.run(&mut Paced {
            inner: self.backend,
            #[cfg(test)]
            reported: None,
            #[cfg(test)]
            _close: None,
            deadline: Instant::now(),
            wait,
            #[cfg(test)]
            input: self.input,
        })
    }
}

// Pace just the desktop fake. Headless captures can still run at full speed.
struct Paced<T, F> {
    inner: T,
    #[cfg(test)]
    reported: Option<DuplexInfo>,
    #[cfg(test)]
    _close: Option<fixtures::StreamClose>,
    deadline: Instant,
    wait: F,
    #[cfg(test)]
    input: FakeInput,
}

impl<F: Fn(Duration) + Copy> DuplexBackend for Paced<FakeBackend, F> {
    type Error = FakeError;
    type Stream = Paced<FakeStream, F>;

    fn prepare(
        &mut self,
        config: &DuplexConfig,
        required: RequiredChannels,
    ) -> Result<Self::Stream, PrepareError<FakeError>> {
        #[cfg(test)]
        if matches!(self.input, FakeInput::SetupFailure) {
            return Err(PrepareError::Backend(FakeError::DelayTooLong));
        }
        let inner = self.inner.prepare(config, required)?;
        Ok(Paced {
            #[cfg(test)]
            reported: match self.input {
                FakeInput::MinimumRoundTrip(frames) => Some(DuplexInfo {
                    minimum_round_trip_frames: Some(frames),
                    ..inner.streams().clone()
                }),
                _ => None,
            },
            #[cfg(test)]
            _close: Some(fixtures::StreamClose),
            inner,
            deadline: self.deadline,
            wait: self.wait,
            #[cfg(test)]
            input: self.input,
        })
    }
}

impl<F: Fn(Duration) + Copy> DuplexStream for Paced<FakeStream, F> {
    type Error = FakeError;

    fn streams(&self) -> &DuplexInfo {
        #[cfg(test)]
        if let Some(info) = &self.reported {
            return info;
        }
        self.inner.streams()
    }

    fn exchange(&mut self, output: &[f32], input: &mut InputBlock<'_>) -> Result<usize, FakeError> {
        let frames = self.inner.exchange(output, input)?;
        #[cfg(test)]
        self.input.process(input)?;
        self.deadline +=
            Duration::from_secs_f64(frames as f64 / self.streams().input.rate_hz as f64);
        (self.wait)(self.deadline.saturating_duration_since(Instant::now()));
        Ok(frames)
    }

    fn has_pending_input(&self, channel: u16) -> bool {
        self.inner.has_pending_input(channel)
    }
}
