use crate::{MeasurementId, ProjectData, ProjectError, Recording, RecordingId, Source};
use audio_toolkit_analysis::{AnalysisError, Measurement, SweepAnalysis};
use audio_toolkit_measurement::SweepRecording;
use std::sync::Arc;

#[derive(Debug)]
pub enum Analysis {
    Pending,
    Complete(Arc<Measurement>),
    Failed(AnalysisError),
}

/// The selected input supplies the response. The generated sweep supplies
/// the reference signal and sets time zero.
#[derive(Debug)]
pub struct SweepResult {
    pub recording: RecordingId,
    pub settings: SweepAnalysis,
    pub version: u32,
    pub analysis: Analysis,
}

impl SweepResult {
    pub fn result(&self) -> Option<&Arc<Measurement>> {
        match &self.analysis {
            Analysis::Complete(result) => Some(result),
            _ => None,
        }
    }

    fn retry_limit(&self) -> usize {
        SweepAnalysis::new(self.settings.response_input_index).max_fft_points
    }

    pub fn can_retry(&self) -> bool {
        matches!(self.analysis, Analysis::Failed(AnalysisError::FftLimit { required })
            if required <= self.retry_limit())
    }
}

pub struct AnalysisJob {
    origin: Arc<()>,
    id: MeasurementId,
    audio: Arc<SweepRecording>,
    settings: SweepAnalysis,
}

pub struct AnalysisOutcome {
    job: AnalysisJob,
    result: Result<Measurement, AnalysisError>,
}

impl AnalysisJob {
    pub fn run(self) -> AnalysisOutcome {
        let result = self.settings.analyze(&self.audio);
        AnalysisOutcome { job: self, result }
    }
}

impl ProjectData {
    pub fn add_sweep(
        &mut self,
        recording: RecordingId,
        settings: SweepAnalysis,
    ) -> Result<MeasurementId, ProjectError> {
        let audio = self.sweep_recording(recording)?;
        if audio.input(settings.response_input_index).is_none() {
            return Err(ProjectError::MissingInput(settings.response_input_index));
        }
        Ok(self.insert(Source::Sweep(SweepResult {
            recording,
            settings,
            version: SweepAnalysis::VERSION,
            analysis: Analysis::Pending,
        })))
    }

    pub fn sweep(&self, id: MeasurementId) -> Result<&SweepResult, ProjectError> {
        let Source::Sweep(sweep) = &self.measurement(id)?.source else {
            return Err(ProjectError::WrongSource);
        };
        Ok(sweep)
    }

    fn sweep_mut(&mut self, id: MeasurementId) -> Result<&mut SweepResult, ProjectError> {
        let entry = self
            .measurements
            .get_mut(&id)
            .ok_or(ProjectError::MissingMeasurement(id))?;
        let Source::Sweep(sweep) = &mut entry.source else {
            return Err(ProjectError::WrongSource);
        };
        Ok(sweep)
    }

    pub fn sweep_audio(&self, id: MeasurementId) -> Result<&Arc<SweepRecording>, ProjectError> {
        self.sweep_recording(self.sweep(id)?.recording)
    }

    fn sweep_recording(&self, id: RecordingId) -> Result<&Arc<SweepRecording>, ProjectError> {
        let Recording::Sweep(audio) = self.recording(id)? else {
            return Err(ProjectError::WrongSource);
        };
        Ok(audio)
    }

    pub fn analysis(&self, id: MeasurementId) -> Result<AnalysisJob, ProjectError> {
        let sweep = self.sweep(id)?;
        if !matches!(sweep.analysis, Analysis::Pending) {
            return Err(ProjectError::WrongAnalysis);
        }
        Ok(AnalysisJob {
            origin: self.origin.clone(),
            id,
            audio: self.sweep_audio(id)?.clone(),
            settings: sweep.settings,
        })
    }

    pub fn finish(&mut self, outcome: AnalysisOutcome) -> Result<(), ProjectError> {
        let AnalysisOutcome { job, result } = outcome;
        if !Arc::ptr_eq(&self.origin, &job.origin) {
            return Err(ProjectError::WrongAnalysis);
        }
        let sweep = self.sweep_mut(job.id)?;
        if !matches!(sweep.analysis, Analysis::Pending) || sweep.settings != job.settings {
            return Err(ProjectError::WrongAnalysis);
        }
        sweep.analysis = match result {
            Ok(m) => Analysis::Complete(Arc::new(m)),
            Err(e) => Analysis::Failed(e),
        };
        Ok(())
    }

    pub fn retry(&mut self, id: MeasurementId) -> Result<(), ProjectError> {
        if !self.sweep(id)?.can_retry() {
            return Err(ProjectError::WrongAnalysis);
        }
        let sweep = self.sweep_mut(id)?;
        sweep.settings.max_fft_points = sweep.retry_limit();
        sweep.version = SweepAnalysis::VERSION;
        sweep.analysis = Analysis::Pending;
        Ok(())
    }
}
