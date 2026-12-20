use std::{sync::Arc, time::Duration};

use thiserror::Error;

use crate::{Sweep, SweepError, SweepSettings};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Channel {
    pub device_id: String,
    pub description: String,
    /// Zero-based index in this device's stream.
    pub index: u16,
}

impl Channel {
    pub(crate) fn same_channel(&self, other: &Self) -> bool {
        self.device_id == other.device_id && self.index == other.index
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputRole {
    Microphone,
    ElectricalLoopback,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeasurementPath {
    pub host: String,
    /// The sole excitation channel. All other outputs carry silence.
    pub output: Channel,
    pub input: Channel,
    pub input_role: InputRole,
}

#[derive(Clone, Debug)]
pub struct CaptureSettings {
    pub project_rate_hz: u32,
    pub path: MeasurementPath,
    pub sweep: SweepSettings,
}

#[derive(Debug)]
pub struct Stream {
    pub rate_hz: u32,
    pub channels: u16,
    pub format: String,
    pub buffer_frames: Option<u32>,
    /// Relative to the backend's clock origin, when available.
    pub first_sample_time: Option<Duration>,
}

#[derive(Debug)]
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
}

impl Streams {
    pub fn validate(&self, path: &MeasurementPath, rate_hz: u32) -> Result<(), ConfigurationError> {
        for (direction, stream, channel) in [
            ("input", &self.input, &path.input),
            ("output", &self.output, &path.output),
        ] {
            if stream.rate_hz != rate_hz {
                return Err(ConfigurationError::Rate {
                    direction,
                    actual: stream.rate_hz,
                    expected: rate_hz,
                });
            }
            if channel.index >= stream.channels {
                return Err(ConfigurationError::Channel {
                    direction,
                    index: channel.index,
                    channels: stream.channels,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug)]
pub struct Acquisition {
    pub streams: Streams,
    /// Converted samples from the selected input only.
    pub samples: Vec<f32>,
    /// True when the transport knows the response outlasted the tail.
    pub truncated: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    Preparing,
    Recording { frames: usize, total: usize },
}

pub trait Transport {
    type Error: std::error::Error + Send + Sync + 'static;

    /// Check both directions before opening streams. Play the entire sweep
    /// on the excitation output and record the selected input concurrently.
    /// Report progress from the worker, outside any real-time callback.
    fn acquire(
        &mut self,
        path: &MeasurementPath,
        sweep: &Sweep,
        progress: &mut dyn FnMut(Progress),
    ) -> Result<Acquisition, Self::Error>;
}

#[derive(Debug, Error)]
pub enum CaptureError<E> {
    #[error(transparent)]
    Sweep(#[from] SweepError),
    #[error("acquisition failed: {0}")]
    Transport(#[source] E),
    #[error(transparent)]
    Configuration(#[from] ConfigurationError),
    #[error("received {actual} input frames, expected {expected}")]
    FrameCount { actual: usize, expected: usize },
}

/// A channel of the immutable recording, with its identity and role.
#[derive(Debug)]
pub struct RecordedInput<'a> {
    pub channel: &'a Channel,
    pub role: InputRole,
    pub samples: &'a [f32],
}

/// A completed single-path recording. Each direction has one retained
/// channel and one sample per frame, including lead-in and tail.
#[derive(Debug)]
pub struct Recording {
    path: MeasurementPath,
    sweep: Sweep,
    acquired: Acquisition,
}

impl Recording {
    pub fn inputs(&self) -> [RecordedInput<'_>; 1] {
        [RecordedInput {
            channel: &self.path.input,
            role: self.path.input_role,
            samples: self.samples(),
        }]
    }

    pub fn path(&self) -> &MeasurementPath {
        &self.path
    }

    pub fn sweep(&self) -> &Sweep {
        &self.sweep
    }

    pub fn streams(&self) -> &Streams {
        &self.acquired.streams
    }

    pub fn truncated(&self) -> bool {
        self.acquired.truncated
    }

    pub fn clipped(&self) -> bool {
        self.samples().iter().any(|sample| sample.abs() >= 1.)
    }

    pub fn samples(&self) -> &[f32] {
        &self.acquired.samples
    }
}

/// Return ownership of the original samples before attempting any analysis.
pub fn capture<T: Transport>(
    transport: &mut T,
    settings: &CaptureSettings,
    mut progress: impl FnMut(Progress),
) -> Result<Arc<Recording>, CaptureError<T::Error>> {
    progress(Progress::Preparing);
    let sweep = settings.sweep.generate(settings.project_rate_hz)?;
    let acquired = transport
        .acquire(&settings.path, &sweep, &mut progress)
        .map_err(CaptureError::Transport)?;
    acquired.streams.validate(&settings.path, sweep.rate_hz())?;
    if acquired.samples.len() != sweep.samples().len() {
        return Err(CaptureError::FrameCount {
            actual: acquired.samples.len(),
            expected: sweep.samples().len(),
        });
    }
    Ok(Arc::new(Recording {
        path: settings.path.clone(),
        sweep,
        acquired,
    }))
}
