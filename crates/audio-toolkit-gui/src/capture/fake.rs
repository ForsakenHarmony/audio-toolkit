use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use audio_toolkit_measurement::{
    CaptureError, Channel, DuplexBackend, DuplexConfig, DuplexInfo, DuplexStream, FakeBackend,
    FakeConnection, FakeError, FakeStream, InputBlock, PrepareError, RequiredChannels,
    SweepCapture, SweepCaptureSettings, SweepRecording, SweepSettings,
};

#[derive(Default, Clone, Copy)]
pub struct Setup {
    pub device: usize,
    pub input: usize,
    pub output: usize,
    pub rate: usize,
    pub sweep: SweepSettings,
}

impl Setup {
    pub const DELAY_MS: u32 = 10;
    pub const INPUTS: &[&str] = &["Input 1", "Input 2"];
    pub const OUTPUTS: &[&str] = &["Output 1", "Output 2"];
    pub const DEVICES: [(&str, &[f32]); 2] =
        [("Filtered return", &[0.6, 0.25, -0.1]), ("Loopback", &[1.])];
    pub const RATES: [(&str, u32); 2] = [("48,000 Hz", 48_000), ("44,100 Hz", 44_100)];

    pub fn rate_hz(self) -> u32 {
        Self::RATES[self.rate].1
    }

    pub fn stimulus(self) -> audio_toolkit_measurement::Sweep {
        self.sweep
            .generator(self.rate_hz())
            .expect("valid panel settings")
            .sweep()
    }

    pub fn duration_seconds(self) -> f32 {
        let signal = self.stimulus();
        signal.frames() as f32 / signal.rate_hz() as f32
    }

    fn settings(self) -> SweepCaptureSettings {
        let (device, _) = Self::DEVICES[self.device];
        let channel = |names: &[&str], index: usize| Channel {
            description: names[index].into(),
            index: index as u16,
        };
        SweepCaptureSettings {
            stream: DuplexConfig {
                host: "Fake audio".into(),
                input_device: device.into(),
                output_device: device.into(),
                rate_hz: self.rate_hz(),
            },
            inputs: vec![channel(Self::INPUTS, self.input)],
            output: channel(Self::OUTPUTS, self.output),
            sweep: self.sweep,
        }
    }

    pub(super) fn job(self) -> Job {
        let settings = self.settings();
        let connection = FakeConnection {
            output: settings.output.index,
            input: settings.inputs[0].index,
            delay_frames: (settings.stream.rate_hz * Self::DELAY_MS / 1000) as usize,
            impulse: Self::DEVICES[self.device].1.to_vec(),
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
        }
    }
}

pub struct Job {
    pub(super) capture: SweepCapture,
    backend: FakeBackend,
}

impl Job {
    pub fn run(
        self,
        wait: impl Fn(Duration) + Copy,
    ) -> Result<Arc<SweepRecording>, CaptureError<FakeError>> {
        self.capture.run(&mut Paced {
            inner: self.backend,
            deadline: Instant::now(),
            wait,
        })
    }
}

// Pace just the desktop fake. Headless captures can still run at full speed.
struct Paced<T, F> {
    inner: T,
    deadline: Instant,
    wait: F,
}

impl<F: Fn(Duration) + Copy> DuplexBackend for Paced<FakeBackend, F> {
    type Error = FakeError;
    type Stream = Paced<FakeStream, F>;

    fn prepare(
        &mut self,
        config: &DuplexConfig,
        required: RequiredChannels,
    ) -> Result<Self::Stream, PrepareError<FakeError>> {
        Ok(Paced {
            inner: self.inner.prepare(config, required)?,
            deadline: self.deadline,
            wait: self.wait,
        })
    }
}

impl<F: Fn(Duration) + Copy> DuplexStream for Paced<FakeStream, F> {
    type Error = FakeError;

    fn streams(&self) -> &DuplexInfo {
        self.inner.streams()
    }

    fn exchange(&mut self, output: &[f32], input: &mut InputBlock<'_>) -> Result<usize, FakeError> {
        let frames = self.inner.exchange(output, input)?;
        self.deadline +=
            Duration::from_secs_f64(frames as f64 / self.streams().input.rate_hz as f64);
        (self.wait)(self.deadline.saturating_duration_since(Instant::now()));
        Ok(frames)
    }

    fn has_pending_input(&self, channel: u16) -> bool {
        self.inner.has_pending_input(channel)
    }
}
