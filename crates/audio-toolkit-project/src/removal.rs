use crate::{
    MeasurementEntry, MeasurementId, ProjectData, ProjectError, RecordingEntry, RecordingId,
};

pub struct RemovedMeasurement {
    origin: uuid::Uuid,
    position: usize,
    entry: MeasurementEntry,
    // Keep a shared reference so measurements can restore their audio in any order.
    recording: Option<(RecordingId, RecordingEntry)>,
}

impl ProjectData {
    pub fn can_remove_measurement(&self, id: MeasurementId) -> bool {
        self.removable_measurement(id).is_ok()
    }

    fn removable_measurement(&self, id: MeasurementId) -> Result<&MeasurementEntry, ProjectError> {
        let entry = self.measurement(id)?;
        if self
            .measurements()
            .any(|m| m.source.measurement_ids().contains(&id))
        {
            return Err(ProjectError::MeasurementInUse(id));
        }
        Ok(entry)
    }

    /// Removes a measurement only when no other measurement depends on it.
    /// Its recording leaves the project with the last measurement that uses it.
    pub fn remove_measurement(
        &mut self,
        id: MeasurementId,
    ) -> Result<RemovedMeasurement, ProjectError> {
        let entry = self.removable_measurement(id)?;
        let recording = match entry.source.recording_id() {
            Some(id) => Some((id, self.recording_entry(id)?.clone())),
            None => None,
        };

        let (position, _, entry) = self.measurements.shift_remove_full(&id).unwrap();
        if let Some((id, _)) = recording {
            if !self
                .measurements()
                .any(|m| m.source.recording_id() == Some(id))
            {
                self.recordings.remove(&id);
            }
        }

        self.changed();
        Ok(RemovedMeasurement {
            origin: self.origin,
            position,
            entry,
            recording,
        })
    }

    /// Restore in reverse removal order to recover the original positions and
    /// ensure that each measurement's direct sources are present.
    pub fn restore_measurement(&mut self, removed: RemovedMeasurement) -> Result<(), ProjectError> {
        if removed.origin != self.origin {
            return Err(ProjectError::WrongProject);
        }
        for &id in removed.entry.source.measurement_ids() {
            self.measurement(id)?;
        }

        if let Some((id, recording)) = removed.recording {
            self.recordings.entry(id).or_insert(recording);
        }
        let position = removed.position.min(self.measurements.len());
        self.measurements
            .shift_insert(position, removed.entry.id, removed.entry);
        self.changed();
        Ok(())
    }
}
