use std::time::Duration;
use thiserror::Error;

#[derive(Clone, Debug)]
pub struct Stream {
    pub rate_hz: u32,
    pub channels: u16,
    pub format: String,
    pub buffer_frames: Option<u32>,
    /// Relative to the backend's clock origin, when available.
    pub first_sample_time: Option<Duration>,
}

#[derive(Clone, Debug)]
pub struct Streams {
    pub input: Stream,
    pub output: Stream,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ConfigurationError {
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
    #[error("input and output blocks must have the same number of complete frames")]
    BlockSize,
    #[error("fake response exceeds the delay buffer limit")]
    DelayTooLong,
}

/// Device selection only. Routing and channel roles belong to the caller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamConfig {
    pub host: String,
    pub input_device: String,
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

pub trait AudioBackend {
    type Error: std::error::Error + Send + Sync + 'static;
    type Stream: AudioStream<Error = Self::Error>;

    /// Check both devices and select compatible layouts before opening
    /// native streams. Start I/O on the first exchange. Drop to close.
    fn prepare(
        &mut self,
        config: &StreamConfig,
        required: RequiredChannels,
    ) -> Result<Self::Stream, Self::Error>;
}

/// Worker-side interface. Native callbacks can run independently through
/// bounded queues. Never call application code from a real-time callback.
pub trait AudioStream {
    type Error: std::error::Error + Send + Sync + 'static;

    fn streams(&self) -> &Streams;

    /// Exchange frame-aligned, interleaved blocks of equal duration. Fill
    /// every input channel and report the number of input frames received.
    /// No total duration is implied. Implementations must bound the wait.
    fn exchange(&mut self, output: &[f32], input: &mut [f32]) -> Result<usize, Self::Error>;

    /// True only when the backend knows more signal remains in flight.
    fn has_pending_input(&self, _channel: u16) -> bool {
        false
    }
}

impl Streams {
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
