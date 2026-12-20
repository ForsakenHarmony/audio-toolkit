use crate::{StreamConfig, Streams, Sweep};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Channel {
    /// Description of the selected audio device at capture time.
    pub description: String,
    /// Zero-based index in this device's stream.
    pub index: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputRole {
    Microphone,
    ElectricalLoopback,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputChannel {
    pub channel: Channel,
    pub role: InputRole,
}

#[derive(Clone, Copy, Debug)]
pub enum Stimulus {
    LogSweep(Sweep),
}

/// Each channel shares the recording's frame clock and input device.
#[derive(Debug)]
pub struct RecordedInput {
    pub channel: Channel,
    pub role: InputRole,
    pub samples: Vec<f32>,
    /// The backend knows there was still signal in flight when recording ended.
    pub truncated: bool,
}

impl RecordedInput {
    pub fn clipped(&self) -> bool {
        self.samples.iter().any(|sample| sample.abs() >= 1.)
    }
}

/// Completed acquisition, independent of the backend and of any analysis.
#[derive(Debug)]
pub struct Recording {
    pub(crate) config: StreamConfig,
    pub(crate) streams: Streams,
    pub(crate) output: Channel,
    pub(crate) stimulus: Stimulus,
    pub(crate) playback: Vec<f32>,
    pub(crate) inputs: Vec<RecordedInput>,
}

impl Recording {
    pub fn config(&self) -> &StreamConfig {
        &self.config
    }

    pub fn streams(&self) -> &Streams {
        &self.streams
    }

    pub fn output(&self) -> &Channel {
        &self.output
    }

    pub fn inputs(&self) -> &[RecordedInput] {
        &self.inputs
    }

    pub fn stimulus(&self) -> Stimulus {
        self.stimulus
    }

    /// The exact samples sent to the excitation output, including silence.
    pub fn playback(&self) -> &[f32] {
        &self.playback
    }
}
