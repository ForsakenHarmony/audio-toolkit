use std::collections::VecDeque;

use crate::{
    AudioBackend, AudioStream, PrepareError, RequiredChannels, Stream, StreamConfig, Streams,
};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum FakeError {
    #[error("input and output blocks must have the same number of complete frames")]
    BlockSize,
    #[error("fake response exceeds the delay buffer limit")]
    DelayTooLong,
}

pub struct FakeBackend {
    pub config: StreamConfig,
    pub output_channels: u16,
    pub input_channels: u16,
    pub connections: Vec<FakeConnection>,
}

/// A simulated cable with a fixed delay and causal FIR filter.
#[derive(Clone, Debug)]
pub struct FakeConnection {
    pub output: u16,
    pub input: u16,
    pub delay_frames: usize,
    /// An empty filter produces silence. One tap sets the gain.
    pub impulse: Vec<f32>,
}

struct Cable {
    connection: FakeConnection,
    history: VecDeque<f32>,
    pending: usize,
}

impl Cable {
    fn new(mut connection: FakeConnection) -> Result<Self, FakeError> {
        while connection.impulse.last() == Some(&0.) {
            connection.impulse.pop();
        }
        let length = connection
            .delay_frames
            .checked_add(connection.impulse.len())
            .filter(|&n| n <= 1 << 22)
            .ok_or(FakeError::DelayTooLong)?;
        Ok(Self {
            connection,
            history: vec![0.; length].into(),
            pending: 0,
        })
    }

    fn process(&mut self, sample: f32) -> f32 {
        if self.connection.impulse.is_empty() {
            return 0.;
        }
        self.history.pop_back();
        self.history.push_front(sample);
        self.pending = if sample != 0. {
            self.history.len() - 1
        } else {
            self.pending.saturating_sub(1)
        };
        self.history
            .range(self.connection.delay_frames..)
            .zip(&self.connection.impulse)
            .map(|(x, tap)| x * tap)
            .sum()
    }
}

pub struct FakeStream {
    streams: Streams,
    cables: Vec<Cable>,
}

impl AudioBackend for FakeBackend {
    type Error = FakeError;
    type Stream = FakeStream;

    fn prepare(
        &mut self,
        config: &StreamConfig,
        required: RequiredChannels,
    ) -> Result<FakeStream, PrepareError<Self::Error>> {
        let stream = |channels, device: &str| Stream {
            device_description: device.to_owned(),
            rate_hz: self.config.rate_hz,
            channels,
            format: "f32".into(),
            buffer_frames: None,
            first_sample_time: None,
        };
        let streams = Streams {
            input: stream(self.input_channels, &config.input_device),
            output: stream(self.output_channels, &config.output_device),
            minimum_round_trip_frames: Some(0),
        };
        streams.validate_rate(config.rate_hz)?;
        streams.validate_channels(required)?;
        let mut cables = Vec::new();
        if config == &self.config {
            for connection in &self.connections {
                streams.validate_channels(RequiredChannels {
                    highest_input: connection.input,
                    highest_output: connection.output,
                })?;
                cables.push(Cable::new(connection.clone()).map_err(PrepareError::Backend)?);
            }
        }
        Ok(FakeStream { streams, cables })
    }
}

impl AudioStream for FakeStream {
    type Error = FakeError;

    fn streams(&self) -> &Streams {
        &self.streams
    }

    fn exchange(&mut self, output: &[f32], input: &mut [f32]) -> Result<usize, Self::Error> {
        let (ins, outs) = (
            self.streams.input.channels as usize,
            self.streams.output.channels as usize,
        );
        if ins == 0
            || outs == 0
            || !input.len().is_multiple_of(ins)
            || !output.len().is_multiple_of(outs)
            || input.len() / ins != output.len() / outs
        {
            return Err(FakeError::BlockSize);
        }
        input.fill(0.);
        for (src, dst) in output.chunks_exact(outs).zip(input.chunks_exact_mut(ins)) {
            for cable in &mut self.cables {
                let x = src[cable.connection.output as usize];
                dst[cable.connection.input as usize] += cable.process(x);
            }
        }
        Ok(input.len() / ins)
    }

    fn has_pending_input(&self, channel: u16) -> bool {
        self.cables
            .iter()
            .any(|c| c.connection.input == channel && c.pending > 0)
    }
}
