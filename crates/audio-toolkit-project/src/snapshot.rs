use crate::{AudioRouting, ProjectAudio, ProjectData, ProjectError};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SnapshotId {
    pub project: Uuid,
    pub revision: u64,
}

impl Default for SnapshotId {
    fn default() -> Self {
        Self {
            project: Uuid::new_v4(),
            revision: 0,
        }
    }
}

/// A fixed revision for a background save. The sample and result buffers are shared.
pub struct ProjectSnapshot(pub(crate) ProjectData);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveOutcome {
    Saved,
    Failed(crate::FileError),
    Cancelled,
    Discarded,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveReport {
    /// Copies can share a snapshot ID even when their edits differ.
    pub session: Uuid,
    pub snapshot: SnapshotId,
    pub outcome: SaveOutcome,
}

impl ProjectSnapshot {
    pub fn session(&self) -> Uuid {
        self.0.origin
    }

    pub fn id(&self) -> SnapshotId {
        self.0.id
    }

    /// File commands and headless tests can deliver the same completion after later edits.
    pub fn report(&self, outcome: SaveOutcome) -> SaveReport {
        SaveReport {
            session: self.session(),
            snapshot: self.id(),
            outcome,
        }
    }
}

impl ProjectData {
    pub fn id(&self) -> SnapshotId {
        self.id
    }

    pub fn sample_rate(&self) -> u32 {
        match &self.audio {
            ProjectAudio::Unrouted(rate) => *rate,
            ProjectAudio::Routed(route) => route.rate_hz,
        }
    }

    pub fn routing(&self) -> Option<&AudioRouting> {
        match &self.audio {
            ProjectAudio::Unrouted(_) => None,
            ProjectAudio::Routed(route) => Some(route),
        }
    }

    /// Clearing a route keeps the project's current sample rate.
    pub fn set_routing(&mut self, route: Option<AudioRouting>) -> Result<(), ProjectError> {
        if self.routing() == route.as_ref() {
            return Ok(());
        }
        self.audio = match route {
            Some(route) if route.rate_hz == 0 => return Err(ProjectError::InvalidRate),
            Some(route) => ProjectAudio::Routed(route),
            None => ProjectAudio::Unrouted(self.sample_rate()),
        };
        self.changed();
        Ok(())
    }

    pub fn set_sample_rate(&mut self, rate_hz: u32) -> Result<(), ProjectError> {
        if rate_hz == 0 {
            return Err(ProjectError::InvalidRate);
        }
        let current = match &mut self.audio {
            ProjectAudio::Unrouted(rate) => rate,
            ProjectAudio::Routed(route) => &mut route.rate_hz,
        };
        if *current != rate_hz {
            *current = rate_hz;
            self.changed();
        }
        Ok(())
    }

    pub(crate) fn changed(&mut self) {
        self.id.revision += 1;
    }

    pub fn snapshot(&self) -> ProjectSnapshot {
        ProjectSnapshot(Self {
            id: self.id,
            audio: self.audio.clone(),
            recordings: self.recordings.clone(),
            measurements: self.measurements.clone(),
            origin: self.origin,
            next_recording: self.next_recording,
            next_measurement: self.next_measurement,
        })
    }
}
