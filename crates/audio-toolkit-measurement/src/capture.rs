use audio_toolkit_units::SamplePeak;
use std::{collections::HashSet, sync::Arc};

use thiserror::Error;

use crate::{
    input::InputCollector, CaptureControl, Channel, ConfigurationError, DuplexBackend,
    DuplexConfig, DuplexStream, InputBlock, PrepareError, Progress, RequiredChannels,
    SignalGenerator, SweepError, SweepPlayback, SweepRecording, SweepSettings,
};

#[derive(Clone, Debug)]
pub struct SweepCaptureSettings {
    pub stream: DuplexConfig,
    pub output: Channel,
    /// Selected input channels in recording order.
    pub inputs: Vec<Channel>,
    pub sweep: SweepSettings,
}

#[derive(Debug, Error)]
pub enum CaptureError<E> {
    #[error(transparent)]
    Sweep(#[from] SweepError),
    #[error("audio I/O failed")]
    Backend(#[source] E),
    #[error(transparent)]
    Configuration(#[from] ConfigurationError),
    #[error("select at least one input channel, with no duplicates")]
    InvalidInputs,
    #[error(
        "recording tail of {tail} frames cannot cover the minimum round trip of {minimum} frames"
    )]
    TailTooShort { tail: usize, minimum: usize },
    #[error("recording would exceed 128 MiB of sample data")]
    RecordingTooLarge,
    #[error("received {actual} frames in a block of {expected}")]
    FrameCount { actual: usize, expected: usize },
    #[error("capture cancelled")]
    Cancelled,
}

impl<E> From<PrepareError<E>> for CaptureError<E> {
    fn from(error: PrepareError<E>) -> Self {
        match error {
            PrepareError::Configuration(error) => Self::Configuration(error),
            PrepareError::Backend(error) => Self::Backend(error),
        }
    }
}

/// One duplex sweep. Run inline or move it to an application worker.
pub struct SweepCapture {
    settings: SweepCaptureSettings,
    control: CaptureControl,
}

impl SweepCapture {
    pub fn new(settings: SweepCaptureSettings) -> Self {
        Self {
            control: CaptureControl::new(settings.inputs.len()),
            settings,
        }
    }

    pub fn control(&self) -> CaptureControl {
        self.control.clone()
    }

    pub fn run<B: DuplexBackend>(
        self,
        backend: &mut B,
    ) -> Result<Arc<SweepRecording>, CaptureError<B::Error>> {
        let control = self.control();
        let result = self.acquire(backend);

        let state = match &result {
            Ok(_) => Progress::Recorded,
            Err(CaptureError::Cancelled) => Progress::Cancelled,
            Err(_) => Progress::Failed,
        };

        if !control.finish(state) {
            return Err(CaptureError::Cancelled);
        }

        result.map(Arc::new)
    }

    fn acquire<B: DuplexBackend>(
        self,
        backend: &mut B,
    ) -> Result<SweepRecording, CaptureError<B::Error>> {
        let settings = self.settings;
        if !self.control.advance(Progress::Preparing) {
            return Err(CaptureError::Cancelled);
        }

        let mut generator = settings.sweep.generator(settings.stream.rate_hz)?;
        let sweep = generator.sweep();

        let mut selected_inputs = HashSet::new();
        for input in &settings.inputs {
            if !selected_inputs.insert(input.index) {
                return Err(CaptureError::InvalidInputs);
            }
        }

        let required = RequiredChannels {
            highest_input: selected_inputs
                .into_iter()
                .max()
                .ok_or(CaptureError::InvalidInputs)?,
            highest_output: settings.output.index,
        };

        // Bound the combined retained input and playback buffers per request.
        const MAX_SAMPLES: usize = 128 * 1024 * 1024 / size_of::<f32>();
        let total = sweep.frames();
        if total > MAX_SAMPLES / (1 + settings.inputs.len()) {
            return Err(CaptureError::RecordingTooLarge);
        }

        let mut stream = backend.prepare(&settings.stream, required)?;
        if self.control.progress() == Progress::Stopping {
            return Err(CaptureError::Cancelled);
        }

        let info = stream.streams();
        info.validate_rate(settings.stream.rate_hz)?;
        info.validate_channels(required)?;

        let tail = sweep.tail_frames();
        if let Some(minimum) = info.minimum_round_trip_frames.filter(|&n| n > tail) {
            return Err(CaptureError::TailTooShort { tail, minimum });
        }

        let mut inputs = InputCollector::new(settings.inputs, total);
        let mut playback = vec![0.; total];

        record_blocks(
            &self.control,
            &mut stream,
            &mut generator,
            settings.output.index,
            &mut playback,
            &mut inputs,
        )?;

        let mut inputs = inputs.finish();
        for input in &mut inputs {
            input.truncated = stream.has_pending_input(input.channel.index);
        }

        Ok(SweepRecording {
            config: settings.stream,
            streams: stream.streams().clone(),
            playback: SweepPlayback {
                output: settings.output,
                sweep,
                samples: playback,
            },
            inputs,
        })
    }
}

fn record_blocks<S: DuplexStream>(
    control: &CaptureControl,
    stream: &mut S,
    generator: &mut impl SignalGenerator,
    output_index: u16,
    playback: &mut [f32],
    inputs: &mut InputCollector,
) -> Result<(), CaptureError<S::Error>> {
    let info = stream.streams();
    let total = playback.len();
    let input_channels = info.input.channels as usize;
    let output_channels = info.output.channels as usize;

    // Keep scratch buffers bounded even for devices with many channels.
    let block_frames = 1_024.min(65_536 / input_channels.max(output_channels));
    let mut output_block = vec![0.; block_frames * output_channels];
    let mut input_samples = vec![0.; block_frames * input_channels];
    let mut full_scale = vec![false; input_channels];

    let mut frames = 0;
    if !control.advance(Progress::Recording { frames, total }) {
        return Err(CaptureError::Cancelled);
    }

    for playback_block in playback.chunks_mut(block_frames) {
        generator.render(playback_block);

        let frame_count = playback_block.len();
        let output = &mut output_block[..frame_count * output_channels];
        let output_frames = output.chunks_exact_mut(output_channels);
        for (frame, sample) in output_frames.zip(playback_block.iter()) {
            frame[output_index as usize] = *sample;
        }

        let mut input = InputBlock::new(
            &mut input_samples[..frame_count * input_channels],
            &mut full_scale,
        );
        let actual = stream
            .exchange(output, &mut input)
            .map_err(CaptureError::Backend)?;
        if actual != frame_count {
            return Err(CaptureError::FrameCount {
                actual,
                expected: frame_count,
            });
        }

        inputs.append(&input);
        frames += frame_count;
        let next = if frames == total {
            Progress::Finishing
        } else {
            Progress::Recording { frames, total }
        };
        if !control.publish_block(next, SamplePeak::measure(playback_block), &inputs.levels) {
            return Err(CaptureError::Cancelled);
        }
    }

    Ok(())
}
