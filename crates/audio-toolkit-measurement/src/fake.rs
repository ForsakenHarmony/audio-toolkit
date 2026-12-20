use crate::{Acquisition, MeasurementPath, Progress, Stream, Streams, Sweep, Transport};

/// One simulated cable from an output to an input, independent of the
/// selected measurement path. All other connections are silent.
pub struct FakeTransport {
    pub rate_hz: u32,
    pub output_channels: u16,
    pub input_channels: u16,
    pub connection: MeasurementPath,
    pub delay_frames: usize,
    /// Causal FIR taps. Use an empty response for silence or one tap for gain.
    pub impulse: Vec<f32>,
}

impl FakeTransport {
    fn stream(&self, channels: u16) -> Stream {
        Stream {
            rate_hz: self.rate_hz,
            channels,
            format: "f32".into(),
            buffer_frames: None,
            first_sample_time: None,
        }
    }
}

impl Transport for FakeTransport {
    type Error = crate::ConfigurationError;

    fn acquire(
        &mut self,
        path: &MeasurementPath,
        sweep: &Sweep,
        progress: &mut dyn FnMut(Progress),
    ) -> Result<Acquisition, Self::Error> {
        let streams = Streams {
            input: self.stream(self.input_channels),
            output: self.stream(self.output_channels),
        };
        streams.validate(path, sweep.rate_hz())?;
        let total = sweep.samples().len();
        let mut samples = vec![0.; total];
        let connected = self.connection.host == path.host
            && self.connection.output.same_channel(&path.output)
            && self.connection.input.same_channel(&path.input);
        const BLOCK: usize = 1024;
        for (block, chunk) in samples.chunks_mut(BLOCK).enumerate() {
            let start = block * BLOCK;
            if connected {
                for (i, sample) in chunk.iter_mut().enumerate() {
                    if let Some(end) = (start + i).checked_sub(self.delay_frames) {
                        *sample = sweep.samples()[..=end]
                            .iter()
                            .rev()
                            .zip(&self.impulse)
                            .map(|(x, tap)| x * tap)
                            .sum();
                    }
                }
            }
            progress(Progress::Recording {
                frames: start + chunk.len(),
                total,
            });
        }
        let truncated = connected
            && self
                .impulse
                .iter()
                .rposition(|&tap| tap != 0.)
                .is_some_and(|last| self.delay_frames.saturating_add(last) > sweep.tail_frames());
        Ok(Acquisition {
            streams,
            samples,
            truncated,
        })
    }
}
