use std::collections::VecDeque;

use crate::{
    DuplexBackend, DuplexConfig, DuplexInfo, DuplexStream, InputBlock, PrepareError,
    RequiredChannels, StreamInfo,
};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum FakeError {
    #[error("input and output blocks must have the same number of complete frames")]
    BlockSize,
    #[error("fake response exceeds the delay buffer limit")]
    DelayTooLong,
}

pub struct FakeBackend {
    pub config: DuplexConfig,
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
    pending_frames: usize,
}

impl Cable {
    fn new(mut connection: FakeConnection) -> Result<Self, FakeError> {
        while connection.impulse.last() == Some(&0.) {
            connection.impulse.pop();
        }

        let history_len = connection
            .delay_frames
            .checked_add(connection.impulse.len())
            .filter(|&n| n <= 1 << 22)
            .ok_or(FakeError::DelayTooLong)?;

        Ok(Self {
            connection,
            history: vec![0.; history_len].into(),
            pending_frames: 0,
        })
    }

    fn process(&mut self, sample: f32) -> f32 {
        if self.connection.impulse.is_empty() {
            return 0.;
        }

        self.history.pop_back();
        self.history.push_front(sample);

        self.pending_frames = if sample != 0. {
            self.history.len() - 1
        } else {
            self.pending_frames.saturating_sub(1)
        };

        self.history
            .range(self.connection.delay_frames..)
            .zip(&self.connection.impulse)
            .map(|(x, tap)| x * tap)
            .sum()
    }
}

pub struct FakeStream {
    streams: DuplexInfo,
    cables: Vec<Cable>,
}

impl DuplexBackend for FakeBackend {
    type Error = FakeError;
    type Stream = FakeStream;

    fn prepare(
        &mut self,
        config: &DuplexConfig,
        required: RequiredChannels,
    ) -> Result<FakeStream, PrepareError<Self::Error>> {
        let stream = |channels, device: &str| StreamInfo {
            device_description: device.to_owned(),
            rate_hz: self.config.rate_hz,
            channels,
            format: "f32".into(),
            buffer_frames: None,
            first_sample_time: None,
        };

        let streams = DuplexInfo {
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

impl DuplexStream for FakeStream {
    type Error = FakeError;

    fn streams(&self) -> &DuplexInfo {
        &self.streams
    }

    fn exchange(
        &mut self,
        output: &[f32],
        input: &mut InputBlock<'_>,
    ) -> Result<usize, Self::Error> {
        let input_channels = self.streams.input.channels as usize;
        let output_channels = self.streams.output.channels as usize;

        if input_channels == 0
            || output_channels == 0
            || input.full_scale.len() != input_channels
            || !input.samples.len().is_multiple_of(input_channels)
            || !output.len().is_multiple_of(output_channels)
            || input.samples.len() / input_channels != output.len() / output_channels
        {
            return Err(FakeError::BlockSize);
        }

        input.samples.fill(0.);
        let output_frames = output.chunks_exact(output_channels);
        let input_frames = input.samples.chunks_exact_mut(input_channels);

        for (output_frame, input_frame) in output_frames.zip(input_frames) {
            for cable in &mut self.cables {
                let sample = output_frame[cable.connection.output as usize];
                input_frame[cable.connection.input as usize] += cable.process(sample);
            }
        }

        input.check_float_samples();
        Ok(input.samples.len() / input_channels)
    }

    fn has_pending_input(&self, channel: u16) -> bool {
        self.cables
            .iter()
            .any(|cable| cable.connection.input == channel && cable.pending_frames > 0)
    }
}
