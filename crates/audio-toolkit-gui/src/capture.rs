mod fake;
mod folders;
mod hardware;
mod history;
mod report;
mod setup;
#[cfg(test)]
mod tests;

use audio_toolkit_analysis::{AnalysisError, Measurement, SweepAnalysis};
use audio_toolkit_cpal::devices::{Host, Route};
use audio_toolkit_measurement::{
    CaptureControl, CaptureError, CaptureProgress, Progress, RecordedInput, SweepRecording,
};
use std::sync::Arc;

#[cfg(test)]
pub use fake::{on_fake_stream_close, FakeInput};
pub use folders::{FolderId, Row};
pub use report::Report;
pub use setup::{Devices, Hardware, Setup};

pub enum Job {
    Fake(fake::Job, Setup),
    Hardware(hardware::Job),
}

pub enum Failure {
    Cancelled,
    Failed(Report),
}

impl Failure {
    fn from_capture<E>(
        error: CaptureError<E>,
        context: &str,
        device_ids: Option<&str>,
        backend: impl FnOnce(E) -> Report,
    ) -> Self {
        use audio_toolkit_measurement::{ConfigurationError, SweepError};

        let summary = match error {
            CaptureError::Cancelled => return Self::Cancelled,
            CaptureError::Backend(cause) => return Self::Failed(backend(cause)),
            CaptureError::TailTooShort { .. } => "Recording tail too short",
            CaptureError::FrameCount { .. } => "Incomplete audio block",
            CaptureError::RecordingTooLarge => "Recording too large",
            CaptureError::Sweep(SweepError::TooLong) => "Sweep too long",
            CaptureError::Sweep(SweepError::InvalidPeak) => "Playback peak out of range",
            CaptureError::Sweep(SweepError::InvalidRate)
            | CaptureError::Configuration(ConfigurationError::Rate { .. }) => {
                "Sample rate unsupported"
            }
            CaptureError::Configuration(ConfigurationError::Channel { .. }) => {
                "Channel unavailable"
            }
            CaptureError::Configuration(ConfigurationError::InvalidInputs) => {
                "Invalid input selection"
            }
        };
        let operation = if matches!(error, CaptureError::FrameCount { .. }) {
            "Stream audio"
        } else {
            "Prepare sweep"
        };
        let mut details = format!("{operation} · {context}\n{error}");
        if matches!(error, CaptureError::TailTooShort { .. }) {
            details.push_str(". Select a longer tail.");
        }
        if let Some(ids) = device_ids {
            details.push('\n');
            details.push_str(ids);
        }
        Self::Failed(Report {
            summary: summary.into(),
            details,
        })
    }
}

impl Job {
    pub fn run(
        self,
        wait: impl Fn(std::time::Duration) + Copy,
    ) -> Result<Arc<SweepRecording>, Failure> {
        match self {
            Self::Fake(job, setup) => job.run(wait).map_err(|error| setup.capture_failure(error)),
            Self::Hardware(job) => job.run(wait),
        }
    }
}

#[derive(Default)]
pub struct Project {
    setup: Setup,
    confirmed_pipewire: Option<(Setup, Route)>,
    #[cfg(test)]
    pub next_input: FakeInput,
    state: State,
    sweeps: Vec<SweepItem>,
    next_id: usize,
    selected_ids: Vec<usize>,
    history: history::History,
    folders: folders::Folders,
    selection: Option<usize>,
}

pub struct SweepItem {
    pub id: usize,
    pub folder: FolderId,
    pub name: Option<String>,
    pub recording: Arc<SweepRecording>,
    pub analysis: Analysis,
    pub color: u32,
    pub hidden: bool,
}

pub enum Analysis {
    Pending,
    Complete(Arc<Measurement>),
    Failed(AnalysisError),
}

impl SweepItem {
    pub fn measurement(&self) -> Option<&Arc<Measurement>> {
        match &self.analysis {
            Analysis::Complete(m) if !m.impulse().is_empty() => Some(m),
            _ => None,
        }
    }

    pub fn input(&self) -> &RecordedInput {
        &self.recording.inputs()[0]
    }

    pub fn can_retry(&self) -> bool {
        // A retry uses the normal analysis budget. Only a stricter previous
        // budget can change the outcome for these same samples.
        matches!(self.analysis, Analysis::Failed(AnalysisError::FftLimit { required })
            if required <= SweepAnalysis::new(self.input().channel.index).max_fft_points)
    }

    pub fn error(&self) -> Option<&AnalysisError> {
        match &self.analysis {
            Analysis::Failed(error) => Some(error),
            _ => None,
        }
    }

    pub fn analysis_reason(error: &AnalysisError) -> &'static str {
        match error {
            AnalysisError::Truncated => "Response outlasted recording",
            AnalysisError::NonFinite => "Invalid input samples",
            AnalysisError::NonFinitePlayback => "Invalid playback samples",
            AnalysisError::MissingInput(_) => "Input not recorded",
            AnalysisError::FftLimit { .. } => "FFT limit",
        }
    }

    pub fn failure_message(&self, error: &AnalysisError) -> String {
        match error {
            AnalysisError::Truncated =>
                "The response outlasted the recording. Select a longer tail and choose Capture sweep again.".into(),
            AnalysisError::FftLimit { required } if self.can_retry() =>
                format!("Analysis needs a {required}-point FFT. Retry uses the default limit and the same recording without playback."),
            _ => error.to_string(),
        }
    }
}

#[derive(Default)]
enum State {
    #[default]
    Idle,
    Capturing(CaptureControl),
    Analyzing(usize),
    Cancelled,
    Failed(Report),
}

impl Project {
    pub fn is_empty(&self) -> bool {
        self.sweeps.is_empty() && self.folders().len() == 1
    }

    pub fn sweeps(&self) -> &[SweepItem] {
        &self.sweeps
    }

    fn position(&self, id: usize) -> Option<usize> {
        self.sweeps.binary_search_by_key(&id, |item| item.id).ok()
    }

    pub fn sweep(&self, id: usize) -> &SweepItem {
        &self.sweeps[self.position(id).unwrap()]
    }

    fn sweep_mut(&mut self, id: usize) -> &mut SweepItem {
        let pos = self.position(id).unwrap();
        &mut self.sweeps[pos]
    }

    pub fn selected_ids(&self) -> &[usize] {
        &self.selected_ids
    }

    pub fn collapse_selection(&mut self, folder: FolderId) {
        // Keep the inspected sweep when the whole selection is collapsed.
        // Otherwise only visible rows should participate in group commands.
        let visible: Vec<_> = self
            .selected_ids
            .iter()
            .copied()
            .filter(|&id| self.sweep(id).folder != folder)
            .collect();
        if let Some(&last) = visible.last() {
            if !self.selection.is_some_and(|id| visible.contains(&id)) {
                self.selection = Some(last);
            }
            self.selected_ids = visible;
        } else {
            self.selected_ids.clear();
            self.selected_ids.extend(self.selection);
        }
    }

    pub fn select_many(&mut self, primary: usize, ids: Vec<usize>) {
        debug_assert!(ids.contains(&primary));
        self.selection = Some(primary);
        self.selected_ids = ids;
        if !self.busy() {
            self.state = State::Idle;
        }
    }

    pub fn select(&mut self, index: usize) {
        if self.position(index).is_some() {
            self.select_many(index, vec![index]);
            self.sweep_mut(index).hidden = false;
        }
    }

    pub fn selection(&self) -> Option<usize> {
        self.selection
    }

    pub fn selected(&self) -> Option<&SweepItem> {
        self.selection.map(|index| self.sweep(index))
    }

    #[cfg(test)]
    pub fn measurement(&self) -> Option<&Arc<Measurement>> {
        self.selected()?.measurement()
    }

    pub fn visible(&self) -> impl Iterator<Item = (usize, u32, &Arc<Measurement>)> {
        self.sweeps.iter().filter_map(|item| {
            if item.hidden {
                return None;
            }
            Some((item.id, item.color, item.measurement()?))
        })
    }

    pub fn toggle_visibility(&mut self, index: usize) {
        let item = self.sweep_mut(index);
        if item.measurement().is_some() {
            item.hidden = !item.hidden;
        }
    }

    /// None when the group has no traces. Mixed groups hide on the next toggle.
    pub fn group_visibility(&self, ids: &[usize]) -> Option<bool> {
        ids.iter()
            .map(|&id| self.sweep(id))
            .filter(|item| item.measurement().is_some())
            .map(|item| !item.hidden)
            .reduce(|a, b| a || b)
    }

    pub fn toggle_group(&mut self, ids: &[usize]) {
        if let Some(hide) = self.group_visibility(ids) {
            for &id in ids {
                let item = self.sweep_mut(id);
                if item.measurement().is_some() {
                    item.hidden = hide;
                }
            }
        }
    }

    pub fn can_solo(&self) -> bool {
        self.group_visibility(&self.selected_ids).is_some()
    }

    pub fn solo(&mut self) {
        if self.can_solo() {
            for item in &mut self.sweeps {
                item.hidden = !self.selected_ids.contains(&item.id);
            }
        }
    }

    pub fn show_all(&mut self) {
        for item in &mut self.sweeps {
            item.hidden = false;
        }
    }

    pub fn capture_error(&self) -> Option<&Report> {
        match &self.state {
            State::Failed(reason) => Some(reason),
            _ => None,
        }
    }

    pub fn cancelled(&self) -> bool {
        matches!(self.state, State::Cancelled)
    }

    pub fn busy(&self) -> bool {
        matches!(self.state, State::Capturing(_) | State::Analyzing(_))
    }

    pub fn status(&self) -> String {
        match &self.state {
            State::Idle => match self.selected() {
                None => "Idle",
                Some(item) => match item.error() {
                    Some(error) => return format!("Failed · {}", item.failure_message(error)),
                    None => "Complete",
                },
            },
            State::Capturing(control) => return capture_status(control.progress()),
            State::Analyzing(_) => "Analyzing",
            State::Cancelled => "Cancelled",
            State::Failed(report) => return format!("Failed · {}", report.summary),
        }
        .into()
    }

    pub fn confirm_pipewire(&mut self, route: Option<Route>) {
        self.confirmed_pipewire = route.map(|route| (self.setup, route));
    }

    pub fn setup(&self) -> Setup {
        self.setup
    }

    pub fn edit_setup(&mut self, edit: impl FnOnce(&mut Setup)) {
        edit(&mut self.setup);
        self.confirmed_pipewire
            .take_if(|(setup, _)| *setup != self.setup);
    }

    pub fn pipewire_confirmed(&self, route: &Route) -> bool {
        self.confirmed_pipewire
            .as_ref()
            .is_some_and(|(setup, selected)| self.setup == *setup && selected == route)
    }

    pub fn hardware_route<'a>(&self, hosts: &'a [Host]) -> Option<hardware::SelectedRoute<'a>> {
        self.setup.selected_route(hosts).ok().filter(|selection| {
            selection.route.config.host != "PipeWire" || self.pipewire_confirmed(&selection.route)
        })
    }

    pub fn start(&mut self, hosts: &[Host]) -> Option<Job> {
        if self.busy() {
            return None;
        }
        let (control, job) = match self.setup.devices {
            Devices::Fake(index) => {
                let job = self.setup.job(index);
                #[cfg(test)]
                let job = job.with_input(std::mem::take(&mut self.next_input));
                (job.capture.control(), Job::Fake(job, self.setup))
            }
            Devices::Hardware(_) => {
                let route = self.hardware_route(hosts)?;
                let job = hardware::Job::new(self.setup, route);
                #[cfg(test)]
                let job = job.with_input(std::mem::take(&mut self.next_input));
                (job.capture.control(), Job::Hardware(job))
            }
        };
        self.state = State::Capturing(control);
        Some(job)
    }

    pub fn capture_progress(&self) -> Option<CaptureProgress> {
        match &self.state {
            State::Capturing(control) => Some(control.snapshot()),
            _ => None,
        }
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
        result: Result<Arc<SweepRecording>, Failure>,
    ) -> Option<Arc<SweepRecording>> {
        match result {
            Ok(recording) => {
                let index = self.next_id;
                self.next_id += 1;
                // Every sweep has a visible swatch, including failed analyses.
                let color = audio_toolkit_theme::palette::distinct_color(
                    self.sweeps
                        .iter()
                        .map(|item| (item.color, true))
                        .chain(self.deleted_colors()),
                );
                self.sweeps.push(SweepItem {
                    id: index,
                    folder: FolderId::DEFAULT,
                    name: None,
                    recording: recording.clone(),
                    analysis: Analysis::Pending,
                    color,
                    hidden: false,
                });
                self.select_many(index, vec![index]);
                self.state = State::Analyzing(index);
                Some(recording)
            }
            Err(error) => {
                self.state = match error {
                    Failure::Cancelled => State::Cancelled,
                    Failure::Failed(reason) => {
                        self.confirm_pipewire(None);
                        State::Failed(reason)
                    }
                };
                None
            }
        }
    }

    pub fn retry(&mut self) -> Option<Arc<SweepRecording>> {
        if self.busy() {
            return None;
        }
        let index = self.selection?;
        let item = self.sweep_mut(index);
        if !item.can_retry() {
            return None;
        }
        // Solo may have hidden this recording before it had a trace or eye.
        item.hidden = false;
        item.analysis = Analysis::Pending;
        let recording = item.recording.clone();
        self.state = State::Analyzing(index);
        Some(recording)
    }

    pub fn analyzed(&mut self, result: Result<Measurement, AnalysisError>) {
        // A selection change while the worker runs must not redirect its result.
        let State::Analyzing(index) = self.state else {
            return;
        };
        self.sweep_mut(index).analysis = match result {
            Ok(measurement) => Analysis::Complete(Arc::new(measurement)),
            Err(error) => Analysis::Failed(error),
        };
        self.state = State::Idle;
    }
}

pub fn analyze(recording: &Arc<SweepRecording>) -> Result<Measurement, AnalysisError> {
    SweepAnalysis::new(recording.inputs()[0].channel.index).analyze(recording)
}

pub fn capture_status(progress: Progress) -> String {
    match progress {
        Progress::Ready | Progress::Preparing => "Preparing",
        Progress::Recording { frames, total } => {
            return format!("Playing and recording · {}%", frames * 100 / total);
        }
        Progress::Finishing | Progress::Recorded => "Finishing",
        Progress::Stopping => "Stopping",
        Progress::Cancelled => "Cancelled",
        Progress::Failed => "Failed",
    }
    .into()
}
