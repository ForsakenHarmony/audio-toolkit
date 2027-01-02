//! Project data independent of windows, device handles and running analysis jobs.
mod capture_time;
mod removal;
mod snapshot;
mod storage;
mod sweep;

use audio_toolkit_measurement::{InputRecording, SweepRecording};
use capture_time::CaptureTime;
use indexmap::IndexMap;
use std::{collections::BTreeMap, sync::Arc, time::SystemTime};

pub use removal::RemovedMeasurement;
pub use snapshot::{ProjectSnapshot, SaveOutcome, SaveReport, SnapshotId};
pub use storage::{FileError, ProjectFile};
pub use sweep::{Analysis, AnalysisJob, AnalysisOutcome, Calibration, SweepResult};

/// IDs are local to a project. Neither ordering nor a display name identifies a source.
#[derive(
    serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
pub struct RecordingId(pub usize);

#[derive(
    serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
pub struct MeasurementId(pub usize);

#[derive(Clone, Debug)]
struct RecordingEntry {
    audio: Recording,
    captured_at: CaptureTime,
}

#[derive(Clone, Debug)]
pub enum Recording {
    Sweep(Arc<SweepRecording>),
    Inputs(Arc<InputRecording>),
}

#[derive(Clone, Debug)]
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

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MeasurementPosition {
    pub name: String,
    pub horizontal_degrees: Option<f64>,
    pub vertical_degrees: Option<f64>,
    pub distance_m: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MeasurementDetails {
    pub speaker: String,
    pub position: MeasurementPosition,
    pub notes: String,
}

#[derive(Clone, Debug)]
pub struct MeasurementEntry {
    pub id: MeasurementId,
    pub name: Option<String>,
    pub source: Source,
    pub details: MeasurementDetails,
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

#[derive(Clone, Debug)]
enum ProjectAudio {
    Unrouted(u32),
    Routed(AudioRouting),
}

#[derive(Debug)]
pub struct ProjectData {
    id: SnapshotId,
    audio: ProjectAudio,
    recordings: BTreeMap<RecordingId, RecordingEntry>,
    measurements: IndexMap<MeasurementId, MeasurementEntry>,
    // Jobs and undo handles may outlive their project. Local IDs alone cannot identify it.
    origin: uuid::Uuid,
    next_recording: usize,
    next_measurement: usize,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ProjectError {
    #[error("invalid capture time")]
    InvalidCaptureTime,
    #[error("project sample rate must be positive")]
    InvalidRate,
    #[error("unsupported sweep analysis version {0}")]
    UnsupportedAnalysis(u32),
    #[error(transparent)]
    Analysis(#[from] audio_toolkit_analysis::AnalysisError),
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
    #[error("distance must be finite and nonnegative")]
    InvalidDistance,
    #[error("angles must be finite")]
    InvalidAngle,
    #[error("invalid index in measurement order")]
    InvalidPosition,
}

impl Default for ProjectData {
    fn default() -> Self {
        Self {
            id: SnapshotId::default(),
            audio: ProjectAudio::Unrouted(48_000),
            recordings: BTreeMap::new(),
            measurements: IndexMap::new(),
            origin: uuid::Uuid::new_v4(),
            next_recording: 0,
            next_measurement: 0,
        }
    }
}

impl ProjectData {
    pub fn add_recording(&mut self, recording: Recording) -> RecordingId {
        self.add_recording_at(recording, SystemTime::now())
    }

    /// Keep the original capture time when restoring a recording.
    pub fn add_recording_at(&mut self, audio: Recording, captured_at: SystemTime) -> RecordingId {
        let id = RecordingId(self.next_recording);
        self.changed();
        self.next_recording += 1;
        self.recordings.insert(
            id,
            RecordingEntry {
                audio,
                captured_at: captured_at.into(),
            },
        );
        id
    }

    pub fn recording(&self, id: RecordingId) -> Result<&Recording, ProjectError> {
        Ok(&self.recording_entry(id)?.audio)
    }

    pub fn captured_at(&self, id: RecordingId) -> Result<SystemTime, ProjectError> {
        self.recording_entry(id)?.captured_at.system_time()
    }

    fn recording_entry(&self, id: RecordingId) -> Result<&RecordingEntry, ProjectError> {
        self.recordings
            .get(&id)
            .ok_or(ProjectError::MissingRecording(id))
    }

    pub fn recordings(&self) -> impl Iterator<Item = (RecordingId, &Recording)> {
        self.recordings
            .iter()
            .map(|(&id, entry)| (id, &entry.audio))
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
        self.changed();
        self.next_measurement += 1;
        self.measurements.insert(
            id,
            MeasurementEntry {
                id,
                name: None,
                details: MeasurementDetails::default(),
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

    pub fn set_details(
        &mut self,
        id: MeasurementId,
        details: MeasurementDetails,
    ) -> Result<MeasurementDetails, ProjectError> {
        let position = &details.position;
        if position
            .distance_m
            .is_some_and(|d| !d.is_finite() || d < 0.)
        {
            return Err(ProjectError::InvalidDistance);
        }
        if [position.horizontal_degrees, position.vertical_degrees]
            .into_iter()
            .flatten()
            .any(|a| !a.is_finite())
        {
            return Err(ProjectError::InvalidAngle);
        }
        let entry = self.measurement_mut(id)?;
        let previous = std::mem::replace(&mut entry.details, details);
        if previous != entry.details {
            self.changed();
        }
        Ok(previous)
    }

    fn measurement_mut(
        &mut self,
        id: MeasurementId,
    ) -> Result<&mut MeasurementEntry, ProjectError> {
        self.measurements
            .get_mut(&id)
            .ok_or(ProjectError::MissingMeasurement(id))
    }

    pub fn rename(
        &mut self,
        id: MeasurementId,
        name: Option<String>,
    ) -> Result<Option<String>, ProjectError> {
        let entry = self.measurement_mut(id)?;
        let previous = std::mem::replace(&mut entry.name, name);
        if previous != entry.name {
            self.changed();
        }
        Ok(previous)
    }

    pub fn move_to(&mut self, id: MeasurementId, position: usize) -> Result<(), ProjectError> {
        let old = self
            .measurement_position(id)
            .ok_or(ProjectError::MissingMeasurement(id))?;
        if position >= self.measurements.len() {
            return Err(ProjectError::InvalidPosition);
        }
        if old != position {
            self.measurements.move_index(old, position);
            self.changed();
        }
        Ok(())
    }
}
