mod fake;
mod setup;
#[cfg(test)]
mod tests;

use audio_toolkit_analysis::{AnalysisError, Measurement, SweepAnalysis};
use audio_toolkit_measurement::{
    CaptureControl, CaptureError, FakeError, Progress, SweepRecording,
};
use std::sync::Arc;

pub use setup::{Devices, Hardware, Setup};

#[derive(Default)]
pub struct Project {
    pub setup: Setup,
    state: State,
    // Retain original recordings for the session, even when analysis fails.
    recordings: Vec<Arc<SweepRecording>>,
    pub latest: Option<Arc<Measurement>>,
}

#[derive(Default)]
enum State {
    #[default]
    Idle,
    Capturing(CaptureControl),
    Analyzing,
    Complete,
    Cancelled,
    Failed(String),
}

impl Project {
    pub fn failed(&self) -> bool {
        matches!(self.state, State::Failed(_))
    }

    pub fn showing_previous(&self) -> bool {
        self.latest.is_some() && !matches!(self.state, State::Complete)
    }

    pub fn busy(&self) -> bool {
        matches!(self.state, State::Capturing(_) | State::Analyzing)
    }

    pub fn status(&self) -> String {
        match &self.state {
            State::Idle => "Idle",
            State::Capturing(control) => match control.progress() {
                Progress::Ready | Progress::Preparing => "Preparing",
                Progress::Recording { frames, total } => {
                    return format!("Playing and recording · {}%", frames * 100 / total);
                }
                Progress::Finishing | Progress::Recorded => "Finishing",
                Progress::Stopping => "Stopping",
                Progress::Cancelled => "Cancelled",
                Progress::Failed => "Failed",
            },
            State::Analyzing => "Analyzing",
            State::Complete => "Complete",
            State::Cancelled => "Cancelled",
            State::Failed(reason) => return format!("Failed · {reason}"),
        }
        .into()
    }

    pub fn start(&mut self) -> Option<fake::Job> {
        if self.busy() {
            return None;
        }
        let Devices::Fake(index) = self.setup.devices else {
            return None;
        };
        let job = self.setup.job(index);
        self.state = State::Capturing(job.capture.control());
        Some(job)
    }

    pub fn can_stop(&self) -> bool {
        matches!(&self.state, State::Capturing(control) if control.progress().can_stop())
    }

    pub fn stop(&self) {
        if let State::Capturing(control) = &self.state {
            control.stop();
        }
    }

    pub fn captured(
        &mut self,
        result: Result<Arc<SweepRecording>, CaptureError<FakeError>>,
    ) -> Option<Arc<SweepRecording>> {
        match result {
            Ok(recording) => {
                self.recordings.push(recording.clone());
                self.state = State::Analyzing;
                Some(recording)
            }
            Err(error) => {
                self.state = match error {
                    CaptureError::Cancelled => State::Cancelled,
                    _ => State::Failed(error.to_string()),
                };
                None
            }
        }
    }

    pub fn analyzed(&mut self, result: Result<Measurement, AnalysisError>) {
        self.state = match result {
            Ok(measurement) => {
                self.latest = Some(Arc::new(measurement));
                State::Complete
            }
            Err(AnalysisError::Truncated) => State::Failed(
                "The response outlasted the recording. Select a longer tail and choose Capture sweep again.".into(),
            ),
            Err(error) => State::Failed(error.to_string()),
        };
    }
}

pub fn analyze(recording: &Arc<SweepRecording>) -> Result<Measurement, AnalysisError> {
    SweepAnalysis::new(recording.inputs()[0].channel.index).analyze(recording)
}
