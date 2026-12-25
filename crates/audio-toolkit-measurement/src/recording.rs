use crate::{ConfigurationError, DuplexConfig, DuplexInfo, RequiredChannels, Sweep};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Channel {
    /// Channel label within the selected device.
    pub description: String,
    /// Zero-based index in this device's stream.
    pub index: u16,
}

/// The excitation channel, resolved stimulus and exact samples sent to it,
/// including the silent lead-in and tail.
#[derive(Debug)]
pub struct SweepPlayback {
    pub output: Channel,
    pub sweep: Sweep,
    pub samples: Vec<f32>,
}

/// Each channel shares the recording's frame clock and input device.
#[derive(Debug)]
pub struct RecordedInput {
    pub channel: Channel,
    pub samples: Vec<f32>,
    /// At least one native input sample reached full scale during this recording.
    pub reached_full_scale: bool,
    /// The backend knows there was still signal in flight when recording ended.
    pub truncated: bool,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum RecordingError {
    #[error(transparent)]
    Configuration(#[from] ConfigurationError),
    #[error("playback has {actual} frames, expected {expected}")]
    PlaybackLength { expected: usize, actual: usize },
    #[error("input channel {index} has {actual} frames, expected {expected}")]
    InputLength {
        index: u16,
        expected: usize,
        actual: usize,
    },
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error(
    "This operation requires matching sample rates. {first} was recorded at {first_hz} Hz and {second} at {second_hz} Hz."
)]
pub struct SampleRateMismatch {
    pub first: String,
    pub first_hz: u32,
    pub second: String,
    pub second_hz: u32,
}

/// Check rates before combining sample buffers. Comparing responses on their
/// own frequency grids does not require this check.
pub fn require_matching_sample_rates(
    (first, a): (&str, &SweepRecording),
    (second, b): (&str, &SweepRecording),
) -> Result<(), SampleRateMismatch> {
    let first_hz = a.streams().input.rate_hz;
    let second_hz = b.streams().input.rate_hz;
    if first_hz == second_hz {
        return Ok(());
    }

    Err(SampleRateMismatch {
        first: first.into(),
        first_hz,
        second: second.into(),
        second_hz,
    })
}

/// Completed acquisition, independent of the backend and of any analysis.
#[derive(Debug)]
pub struct SweepRecording {
    pub(crate) config: DuplexConfig,
    pub(crate) streams: DuplexInfo,
    pub(crate) playback: SweepPlayback,
    pub(crate) inputs: Vec<RecordedInput>,
}

impl SweepRecording {
    /// Assemble a recording from existing samples, without regenerating the stimulus.
    pub fn from_samples(
        config: DuplexConfig,
        streams: DuplexInfo,
        playback: SweepPlayback,
        inputs: Vec<RecordedInput>,
    ) -> Result<Self, RecordingError> {
        let required =
            RequiredChannels::for_sweep(&playback.output, inputs.iter().map(|i| &i.channel))?;
        streams.validate_channels(required)?;
        streams.validate_rate(config.rate_hz)?;
        if playback.sweep.rate_hz() != config.rate_hz {
            return Err(ConfigurationError::Rate {
                direction: "sweep",
                actual: playback.sweep.rate_hz(),
                expected: config.rate_hz,
            }
            .into());
        }

        let expected = playback.sweep.frames();
        if playback.samples.len() != expected {
            return Err(RecordingError::PlaybackLength {
                expected,
                actual: playback.samples.len(),
            });
        }
        for input in &inputs {
            if input.samples.len() != expected {
                return Err(RecordingError::InputLength {
                    index: input.channel.index,
                    expected,
                    actual: input.samples.len(),
                });
            }
        }

        Ok(Self {
            config,
            streams,
            playback,
            inputs,
        })
    }

    pub fn config(&self) -> &DuplexConfig {
        &self.config
    }

    pub fn streams(&self) -> &DuplexInfo {
        &self.streams
    }

    pub fn inputs(&self) -> &[RecordedInput] {
        &self.inputs
    }

    pub fn playback(&self) -> &SweepPlayback {
        &self.playback
    }
}
