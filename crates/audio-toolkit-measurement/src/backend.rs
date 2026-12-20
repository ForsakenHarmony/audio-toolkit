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

pub trait AudioBackend {
    type Error: std::error::Error + Send + Sync + 'static;
    type Stream: AudioStream<Error = Self::Error>;

    /// Prepare an idle stream and report its actual configuration. Start I/O
    /// on the first exchange, after channel validation. Drop to close it.
    fn open(&mut self, config: &StreamConfig) -> Result<Self::Stream, Self::Error>;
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

impl Stream {
    pub fn validate_channel(
        &self,
        direction: &'static str,
        index: u16,
    ) -> Result<(), ConfigurationError> {
        if index >= self.channels {
            return Err(ConfigurationError::Channel {
                direction,
                index,
                channels: self.channels,
            });
        }
        Ok(())
    }
}

impl Streams {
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
