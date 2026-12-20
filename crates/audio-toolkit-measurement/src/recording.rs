use crate::{DuplexConfig, DuplexInfo, Sweep};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Channel {
    /// Channel label within the selected device.
    pub description: String,
    /// Zero-based index in this device's stream.
    pub index: u16,
}

/// What feeds a physical input. Analysis chooses how to use that signal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputSource {
    Microphone,
    ElectricalLoopback,
    MixerFeed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputChannel {
    pub channel: Channel,
    pub source: InputSource,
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
    pub source: InputSource,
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
pub struct SweepRecording {
    pub(crate) config: DuplexConfig,
    pub(crate) streams: DuplexInfo,
    pub(crate) playback: SweepPlayback,
    pub(crate) inputs: Vec<RecordedInput>,
}

impl SweepRecording {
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
