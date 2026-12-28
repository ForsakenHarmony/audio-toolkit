use crate::{
    MeasurementEntry, MeasurementId, ProjectData, ProjectError, Recording, RecordingId, Source,
};
use audio_toolkit_measurement::SweepRecording;
use std::sync::Arc;

pub struct RemovedSweep {
    origin: Arc<()>,
    position: usize,
    entry: MeasurementEntry,
    recording: RecordingId,
    audio: Arc<SweepRecording>,
}

impl ProjectData {
    pub fn is_average_source(&self, id: MeasurementId) -> bool {
        self.measurements()
            .any(|m| matches!(&m.source, Source::Average(ids) if ids.contains(&id)))
    }

    pub fn remove_sweep(&mut self, id: MeasurementId) -> Result<RemovedSweep, ProjectError> {
        let recording = self.sweep(id)?.recording;
        if self.is_average_source(id) {
            return Err(ProjectError::WrongSource);
        }
        let audio = self.sweep_audio(id)?.clone();
        let (position, _, entry) = self.measurements.shift_remove_full(&id).unwrap();
        if !self
            .measurements()
            .any(|m| matches!(&m.source, Source::Sweep(s) if s.recording == recording))
        {
            self.recordings.remove(&recording);
        }
        Ok(RemovedSweep {
            origin: self.origin.clone(),
            position,
            entry,
            recording,
            audio,
        })
    }

    pub fn restore_sweep(&mut self, removed: RemovedSweep) -> Result<(), ProjectError> {
        if !Arc::ptr_eq(&removed.origin, &self.origin) {
            return Err(ProjectError::WrongSource);
        }
        self.recordings
            .entry(removed.recording)
            .or_insert(Recording::Sweep(removed.audio));
        let position = removed.position.min(self.measurements.len());
        self.measurements
            .shift_insert(position, removed.entry.id, removed.entry);
        Ok(())
    }
}
