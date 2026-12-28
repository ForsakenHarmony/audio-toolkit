use std::{collections::HashSet, time::Duration};

use thiserror::Error;

use crate::{CaptureControl, Channel, InputBlock, Sweep};

#[derive(serde::Serialize, serde::Deserialize, PartialEq, Eq, Clone, Debug)]
pub struct StreamInfo {
    /// Device name for display, captured alongside the ID in DuplexConfig.
    pub device_description: String,
    pub rate_hz: u32,
    pub channels: u16,
    pub format: String,
    pub buffer_frames: Option<u32>,
    /// Relative to the backend's clock origin, when available.
    pub first_sample_time: Option<Duration>,
}

#[derive(serde::Serialize, serde::Deserialize, PartialEq, Eq, Clone, Debug)]
pub struct DuplexInfo {
    pub input: StreamInfo,
    pub output: StreamInfo,
    /// Lower bound on the delay added by the backend and devices, including
    /// any output prefill. Excludes propagation through the system under test.
    pub minimum_round_trip_frames: Option<usize>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ConfigurationError {
    #[error("select at least one input channel, with no duplicates")]
    InvalidInputs,
    #[error("{direction} rate is {actual} Hz, expected {expected} Hz")]
    Rate {
        direction: &'static str,
        actual: u32,
        expected: u32,
    },
    #[error("{direction} channel index {index} is unavailable ({channels} channels)")]
    Channel {
        direction: &'static str,
        index: u16,
        channels: u16,
    },
}

/// Keep incompatible settings distinct from failures of the native audio API.
#[derive(Debug, Error)]
pub enum PrepareError<E> {
    #[error(transparent)]
    Configuration(#[from] ConfigurationError),
    #[error("could not prepare audio devices")]
    Backend(#[source] E),
}

/// Devices for coordinated input and output at the project rate.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct DuplexConfig {
    pub host: String,
    /// Backend device ID for this session.
    pub input_device: String,
    /// Backend device ID for this session.
    pub output_device: String,
    pub rate_hz: u32,
}

/// Highest zero-based channel index needed in each direction. The backend
/// may select a wider layout, for example four outputs for output index 2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RequiredChannels {
    pub highest_input: u16,
    pub highest_output: u16,
}

impl RequiredChannels {
    pub(crate) fn for_sweep<'a>(
        output: &Channel,
        inputs: impl Iterator<Item = &'a Channel>,
    ) -> Result<Self, ConfigurationError> {
        Ok(Self {
            highest_input: Self::highest_input(inputs)?,
            highest_output: output.index,
        })
    }

    pub(crate) fn highest_input<'a>(
        inputs: impl Iterator<Item = &'a Channel>,
    ) -> Result<u16, ConfigurationError> {
        let mut selected = HashSet::new();
        for input in inputs {
            if !selected.insert(input.index) {
                return Err(ConfigurationError::InvalidInputs);
            }
        }
        selected
            .into_iter()
            .max()
            .ok_or(ConfigurationError::InvalidInputs)
    }
}

/// Prepare input and output together for operations such as a sweep.
pub trait DuplexBackend {
    type Error: std::error::Error + Send + Sync + 'static;
    type Stream: DuplexStream<Error = Self::Error>;

    /// Check both devices and select compatible layouts before opening
    /// native streams. Start I/O on the first exchange. Drop to close.
    fn prepare(
        &mut self,
        config: &DuplexConfig,
        required: RequiredChannels,
    ) -> Result<Self::Stream, PrepareError<Self::Error>>;
}

/// Coordinated recording and playback on a worker. Matching frame counts
/// alone cannot establish clock synchronization or round-trip latency.
///
/// Native callbacks can use bounded queues to communicate with the worker.
/// Never call application code from a real-time callback.
pub trait DuplexStream {
    type Error: std::error::Error + Send + Sync + 'static;

    fn streams(&self) -> &DuplexInfo;

    /// Announce the finite sweep before the first exchange. Buffered streams
    /// can distinguish the last callback from an underrun and interrupt waits.
    fn configure_sweep(&mut self, _sweep: Sweep, _control: &CaptureControl) {}

    /// Exchange interleaved blocks of equal duration with a bounded wait.
    /// Success means every output frame was accepted and every input channel
    /// was filled. Return exactly `output.len() / output_channels` frames.
    /// Fail on short transfers, input overruns or output underruns. Never
    /// conceal missing frames by inserting silence or repeating samples.
    ///
    /// Overwrite every full-scale flag in device channel order for this block.
    /// Check native samples before conversion and carry the flags with any
    /// queued audio. Use [InputBlock::copy_converted] to collect them.
    ///
    /// The adapter owns callback buffering. Initial silence for output prefill
    /// adds to the measured delay and must be included in the known minimum
    /// round trip. The recording tail must cover that delay and the response.
    fn exchange(
        &mut self,
        output: &[f32],
        input: &mut InputBlock<'_>,
    ) -> Result<usize, Self::Error>;

    /// Finish queued playback after the coordinator accepts the last input block.
    /// Buffered backends must bound this wait and honor Stop until it finishes.
    fn drain_output(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }

    /// True only when the backend knows more signal remains in flight.
    /// False cannot rule out a late acoustic return on real hardware.
    fn has_pending_input(&self, _channel: u16) -> bool {
        false
    }
}

impl DuplexInfo {
    /// Frame count if both blocks and the flag buffer match the stream layouts.
    pub fn block_frames(&self, output: &[f32], input: &InputBlock<'_>) -> Option<usize> {
        let inputs = usize::from(self.input.channels);
        let outputs = usize::from(self.output.channels);
        if inputs == 0
            || outputs == 0
            || input.full_scale.len() != inputs
            || !input.samples.len().is_multiple_of(inputs)
            || !output.len().is_multiple_of(outputs)
            || input.samples.len() / inputs != output.len() / outputs
        {
            return None;
        }
        Some(output.len() / outputs)
    }

    pub fn validate_channels(&self, required: RequiredChannels) -> Result<(), ConfigurationError> {
        for (direction, channels, index) in [
            ("input", self.input.channels, required.highest_input),
            ("output", self.output.channels, required.highest_output),
        ] {
            if index >= channels {
                return Err(ConfigurationError::Channel {
                    direction,
                    index,
                    channels,
                });
            }
        }

        Ok(())
    }

    pub fn validate_rate(&self, expected: u32) -> Result<(), ConfigurationError> {
        for (direction, stream) in [("input", &self.input), ("output", &self.output)] {
            if stream.rate_hz != expected {
                return Err(ConfigurationError::Rate {
                    direction,
                    actual: stream.rate_hz,
                    expected,
                });
            }
        }

        Ok(())
    }
}
