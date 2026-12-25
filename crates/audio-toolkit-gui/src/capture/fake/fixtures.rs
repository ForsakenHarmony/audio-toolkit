use super::*;

impl crate::capture::Project {
    pub fn capture_with_analysis_failure(&mut self) -> Arc<SweepRecording> {
        let mut job = self.start(&[]).unwrap();
        let crate::capture::Job::Fake(fake, _) = &mut job else {
            unreachable!()
        };
        fake.backend.connections[0].impulse = vec![40.];
        let source = self.captured(job.run(|_| {})).unwrap();

        self.fail_analysis(&source);
        source
    }

    pub fn fail_analysis(&mut self, source: &Arc<SweepRecording>) {
        let mut limited =
            audio_toolkit_analysis::SweepAnalysis::new(source.inputs()[0].channel.index);
        limited.max_fft_points = 1;
        self.analyzed(limited.analyze(source));
    }
}

#[derive(Clone, Copy, Default)]
pub enum FakeInput {
    #[default]
    Normal,
    FullScaleAtFrame(usize),
    I16Max,
    I32BelowMax,
    MinimumRoundTrip(usize),
    SetupFailure,
    StreamFailure,
    FailNextBlock,
}

impl Job {
    // Replace the transport with a fixed cable so wrong routing is visible in the recording.
    pub(in crate::capture) fn test_cable(
        capture: SweepCapture,
        route: audio_toolkit_cpal::devices::Route,
    ) -> Self {
        let backend = FakeBackend {
            config: route.config,
            input_channels: route.input.channels(),
            output_channels: route.output.channels(),
            connections: if route.input.channels() >= 2 && route.output.channels() >= 3 {
                vec![FakeConnection {
                    output: 2,
                    input: 1,
                    delay_frames: 441,
                    impulse: vec![1.],
                }]
            } else {
                vec![]
            },
        };
        Self {
            capture,
            backend,
            input: FakeInput::Normal,
        }
    }

    pub(crate) fn with_input(mut self, input: FakeInput) -> Self {
        self.input = input;
        self
    }
}

impl FakeInput {
    pub(super) fn process(&mut self, input: &mut InputBlock<'_>) -> Result<(), FakeError> {
        let second = match std::mem::take(self) {
            Self::Normal | Self::MinimumRoundTrip(_) => return Ok(()),
            Self::FullScaleAtFrame(frame) => {
                let channels = input.full_scale.len();
                let frames = input.samples.len() / channels;
                if frame < frames {
                    input.samples[frame * channels] = 1.;
                    input.check_float_samples();
                } else {
                    *self = Self::FullScaleAtFrame(frame - frames);
                }
                return Ok(());
            }
            Self::SetupFailure => unreachable!("setup should have failed"),
            Self::StreamFailure => {
                *self = Self::FailNextBlock;
                return Ok(());
            }
            Self::FailNextBlock => return Err(FakeError::BlockSize),
            Self::I16Max => (i16::MAX as f32 / 32768., true),
            Self::I32BelowMax => ((i32::MAX - 1) as f32 / 2147483648., false),
        };
        // Inject a single converted stereo frame during the silent lead-in.
        // Channel 1 always hits full scale, independently of selected channel 2.
        input.copy_converted((0..input.samples.len()).map(|i| match i {
            0 => (-1., true),
            1 => second,
            _ => (0., false),
        }));
        Ok(())
    }
}

// Translate the cable's two injection points to transport errors at the same stage.
pub(in crate::capture) fn cable_failure(
    cause: FakeError,
    device_ids: &str,
) -> audio_toolkit_cpal::CpalError {
    use audio_toolkit_cpal::{devices::RouteError, CpalError, CpalFailure};
    CpalError {
        configuration: device_ids.into(),
        failure: match cause {
            FakeError::DelayTooLong => CpalFailure::Route(RouteError::Device("Input")),
            FakeError::BlockSize => CpalFailure::Timeout("input"),
        },
    }
}

// GPUI's deterministic executor runs the fake stream on the test thread.
thread_local! {
    static ON_CLOSE: std::cell::Cell<Option<Box<dyn FnOnce()>>> = const { std::cell::Cell::new(None) };
}

pub fn on_fake_stream_close(check: impl FnOnce() + 'static) {
    ON_CLOSE.set(Some(Box::new(check)));
}

pub(super) struct StreamClose;

impl Drop for StreamClose {
    fn drop(&mut self) {
        if let Some(check) = ON_CLOSE.take() {
            check();
        }
    }
}
