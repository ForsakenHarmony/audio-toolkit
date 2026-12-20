use std::{collections::HashSet, sync::Arc};

use thiserror::Error;

use crate::{
    AudioBackend, AudioStream, CaptureControl, Channel, ConfigurationError, InputChannel,
    PrepareError, Progress, RecordedInput, Recording, RequiredChannels, SignalGenerator, Stimulus,
    StreamConfig, SweepError, SweepSettings,
};

#[derive(Clone, Debug)]
pub struct CaptureSettings {
    pub stream: StreamConfig,
    pub output: Channel,
    /// Selected input channels in recording order.
    pub inputs: Vec<InputChannel>,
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

/// A single capture command. Run inline or move it to an application worker.
pub struct Capture {
    settings: CaptureSettings,
    control: CaptureControl,
}

impl Capture {
    pub fn new(settings: CaptureSettings) -> Self {
        Self {
            settings,
            control: CaptureControl::new(),
        }
    }

    pub fn control(&self) -> CaptureControl {
        self.control.clone()
    }

    pub fn run<B: AudioBackend>(
        self,
        backend: &mut B,
    ) -> Result<Arc<Recording>, CaptureError<B::Error>> {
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

    fn acquire<B: AudioBackend>(
        self,
        backend: &mut B,
    ) -> Result<Recording, CaptureError<B::Error>> {
        let settings = self.settings;
        if !self.control.advance(Progress::Preparing) {
            return Err(CaptureError::Cancelled);
        }
        let mut generator = settings.sweep.generator(settings.stream.rate_hz)?;
        let sweep = generator.sweep();
        let mut selected = HashSet::new();
        if settings
            .inputs
            .iter()
            .any(|i| !selected.insert(i.channel.index))
        {
            return Err(CaptureError::InvalidInputs);
        }
        let required = RequiredChannels {
            highest_input: selected
                .into_iter()
                .max()
                .ok_or(CaptureError::InvalidInputs)?,
            highest_output: settings.output.index,
        };
        let total = sweep.frames();
        // Bound the combined retained input and playback buffers per request.
        const MAX_SAMPLES: usize = 128 * 1024 * 1024 / size_of::<f32>();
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
        let mut inputs: Vec<_> = settings
            .inputs
            .into_iter()
            .map(|input| RecordedInput {
                channel: input.channel,
                role: input.role,
                samples: Vec::with_capacity(total),
                truncated: false,
            })
            .collect();
        let mut playback = vec![0.; total];
        record_blocks(
            &self.control,
            &mut stream,
            &mut generator,
            settings.output.index,
            &mut playback,
            &mut inputs,
        )?;
        Ok(Recording {
            config: settings.stream,
            streams: stream.streams().clone(),
            output: settings.output,
            stimulus: Stimulus::LogSweep(sweep),
            playback,
            inputs,
        })
    }
}

fn record_blocks<S: AudioStream>(
    control: &CaptureControl,
    stream: &mut S,
    generator: &mut impl SignalGenerator,
    output_index: u16,
    playback: &mut [f32],
    inputs: &mut [RecordedInput],
) -> Result<(), CaptureError<S::Error>> {
    let info = stream.streams();
    let total = playback.len();
    let ins = info.input.channels as usize;
    let outs = info.output.channels as usize;
    // Keep scratch buffers bounded even for devices with many channels.
    let block_frames = 1024.min(65536 / ins.max(outs));
    let mut output_block = vec![0.; block_frames * outs];
    let mut input_block = vec![0.; block_frames * ins];
    for (block, mono) in playback.chunks_mut(block_frames).enumerate() {
        let frames = block * block_frames;
        if !control.advance(Progress::Recording { frames, total }) {
            return Err(CaptureError::Cancelled);
        }
        generator.render(mono);
        let output = &mut output_block[..mono.len() * outs];
        for (frame, sample) in output.chunks_exact_mut(outs).zip(mono.iter()) {
            frame[output_index as usize] = *sample;
        }
        let input = &mut input_block[..mono.len() * ins];
        let actual = stream
            .exchange(output, input)
            .map_err(CaptureError::Backend)?;
        if actual != mono.len() {
            return Err(CaptureError::FrameCount {
                actual,
                expected: mono.len(),
            });
        }
        for channel in inputs.iter_mut() {
            let index = channel.channel.index as usize;
            channel
                .samples
                .extend(input.chunks_exact(ins).map(|frame| frame[index]));
        }
    }
    if !control.advance(Progress::Finishing) {
        return Err(CaptureError::Cancelled);
    }
    for channel in inputs {
        channel.truncated = stream.has_pending_input(channel.channel.index);
    }
    Ok(())
}
