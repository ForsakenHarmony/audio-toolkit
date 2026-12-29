//! Project data independent of windows, device handles and running analysis jobs.
mod removal;
mod sweep;

use audio_toolkit_measurement::{InputRecording, SweepRecording};
use indexmap::IndexMap;
use std::{collections::BTreeMap, sync::Arc};

pub use removal::RemovedMeasurement;
pub use sweep::{Analysis, AnalysisJob, AnalysisOutcome, SweepResult};

/// IDs are local to a project. Neither ordering nor a display name identifies a source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RecordingId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MeasurementId(pub usize);

#[derive(Clone, Debug)]
pub enum Recording {
    Sweep(Arc<SweepRecording>),
    Inputs(Arc<InputRecording>),
}

#[derive(Debug)]
pub enum Source {
    Sweep(SweepResult),
    Average(Vec<MeasurementId>),
    /// The reference input sets time zero. Both indices refer to device channels.
    Live {
        recording: RecordingId,
        measurement: u16,
        reference: u16,
    },
}

impl Source {
    fn recording_id(&self) -> Option<RecordingId> {
        match self {
            Self::Sweep(sweep) => Some(sweep.recording),
            Self::Live { recording, .. } => Some(*recording),
            Self::Average(_) => None,
        }
    }

    fn measurement_ids(&self) -> &[MeasurementId] {
        match self {
            Self::Average(ids) => ids,
            Self::Sweep(_) | Self::Live { .. } => &[],
        }
    }
}

#[derive(Debug)]
pub struct MeasurementEntry {
    pub id: MeasurementId,
    pub name: Option<String>,
    pub source: Source,
}

/// The project rate and host remain meaningful before either device is selected.
/// Opening a project does not activate this route.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AudioRouting {
    pub host: String,
    pub rate_hz: u32,
    pub input: Option<RoutedChannel>,
    pub output: Option<RoutedChannel>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RoutedChannel {
    /// A host-specific identifier. Some hosts reuse IDs after a reconnect.
    pub device_id: String,
    pub device_name: String,
    /// Zero-based index within the device stream.
    pub channel: u16,
}

#[derive(Default, Debug)]
pub struct ProjectData {
    pub routing: Option<AudioRouting>,
    recordings: BTreeMap<RecordingId, Recording>,
    measurements: IndexMap<MeasurementId, MeasurementEntry>,
    // Jobs and undo handles may outlive their project. Local IDs alone cannot identify it.
    origin: Arc<()>,
    next_recording: usize,
    next_measurement: usize,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ProjectError {
    #[error("source is incompatible with the analysis")]
    WrongSource,
    #[error("unknown recording {0:?}")]
    MissingRecording(RecordingId),
    #[error("unknown measurement {0:?}")]
    MissingMeasurement(MeasurementId),
    #[error("another measurement depends on {0:?}")]
    MeasurementInUse(MeasurementId),
    #[error("measurement belongs to another project")]
    WrongProject,
    #[error("input channel {0} was not recorded")]
    MissingInput(u16),
    #[error("analysis does not match the pending measurement")]
    WrongAnalysis,
    #[error("invalid measurement position")]
    InvalidPosition,
}

impl ProjectData {
    pub fn add_recording(&mut self, recording: Recording) -> RecordingId {
        let id = RecordingId(self.next_recording);
        self.next_recording += 1;
        self.recordings.insert(id, recording);
        id
    }

    pub fn recording(&self, id: RecordingId) -> Result<&Recording, ProjectError> {
        self.recordings
            .get(&id)
            .ok_or(ProjectError::MissingRecording(id))
    }

    pub fn recordings(&self) -> impl Iterator<Item = (RecordingId, &Recording)> {
        self.recordings.iter().map(|(&id, audio)| (id, audio))
    }

    pub fn add_live(
        &mut self,
        recording: RecordingId,
        measurement: u16,
        reference: u16,
    ) -> Result<MeasurementId, ProjectError> {
        let Recording::Inputs(audio) = self.recording(recording)? else {
            return Err(ProjectError::WrongSource);
        };
        if measurement == reference {
            return Err(ProjectError::WrongSource);
        }
        for index in [measurement, reference] {
            if !audio.inputs().iter().any(|i| i.channel.index == index) {
                return Err(ProjectError::MissingInput(index));
            }
        }
        Ok(self.insert(Source::Live {
            recording,
            measurement,
            reference,
        }))
    }

    /// Links can only point to existing measurements, so a new average cannot form a cycle.
    pub fn add_average(
        &mut self,
        sources: Vec<MeasurementId>,
    ) -> Result<MeasurementId, ProjectError> {
        let mut unique = std::collections::HashSet::new();
        if sources.is_empty() || !sources.iter().all(|id| unique.insert(*id)) {
            return Err(ProjectError::WrongSource);
        }
        for &id in &sources {
            if matches!(&self.measurement(id)?.source, Source::Sweep(sweep) if sweep.result().is_none())
            {
                return Err(ProjectError::WrongSource);
            }
        }
        Ok(self.insert(Source::Average(sources)))
    }

    fn insert(&mut self, source: Source) -> MeasurementId {
        let id = MeasurementId(self.next_measurement);
        self.next_measurement += 1;
        self.measurements.insert(
            id,
            MeasurementEntry {
                id,
                name: None,
                source,
            },
        );
        id
    }

    pub fn measurements(&self) -> impl ExactSizeIterator<Item = &MeasurementEntry> {
        self.measurements.values()
    }

    pub fn measurement_position(&self, id: MeasurementId) -> Option<usize> {
        self.measurements.get_index_of(&id)
    }

    pub fn measurement(&self, id: MeasurementId) -> Result<&MeasurementEntry, ProjectError> {
        self.measurements
            .get(&id)
            .ok_or(ProjectError::MissingMeasurement(id))
    }

    pub fn rename(
        &mut self,
        id: MeasurementId,
        name: Option<String>,
    ) -> Result<Option<String>, ProjectError> {
        let entry = self
            .measurements
            .get_mut(&id)
            .ok_or(ProjectError::MissingMeasurement(id))?;
        Ok(std::mem::replace(&mut entry.name, name))
    }

    pub fn move_to(&mut self, id: MeasurementId, position: usize) -> Result<(), ProjectError> {
        let old = self
            .measurement_position(id)
            .ok_or(ProjectError::MissingMeasurement(id))?;
        if position >= self.measurements.len() {
            return Err(ProjectError::InvalidPosition);
        }
        self.measurements.move_index(old, position);
        Ok(())
    }
}
