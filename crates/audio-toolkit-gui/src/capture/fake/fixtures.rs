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
    I16Max,
    I32BelowMax,
    SetupFailure,
    StreamFailure,
    FailNextBlock,
}

impl Job {
    pub(crate) fn with_input(mut self, input: FakeInput) -> Self {
        if matches!(input, FakeInput::SetupFailure) {
            self.backend.connections[0].delay_frames = usize::MAX;
        }
        self.input = input;
        self
    }
}

impl FakeInput {
    pub(super) fn process(&mut self, input: &mut InputBlock<'_>) -> Result<(), FakeError> {
        // Inject a single converted stereo frame during the silent lead-in.
        // Channel 1 always hits full scale, independently of selected channel 2.
        let second = match std::mem::take(self) {
            Self::Normal => return Ok(()),
            Self::SetupFailure => unreachable!("setup should have failed"),
            Self::StreamFailure => {
                *self = Self::FailNextBlock;
                return Ok(());
            }
            Self::FailNextBlock => return Err(FakeError::BlockSize),
            Self::I16Max => (i16::MAX as f32 / 32768., true),
            Self::I32BelowMax => ((i32::MAX - 1) as f32 / 2147483648., false),
        };
        input.copy_converted((0..input.samples.len()).map(|i| match i {
            0 => (-1., true),
            1 => second,
            _ => (0., false),
        }));
        Ok(())
    }
}
