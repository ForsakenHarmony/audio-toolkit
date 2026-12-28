mod fake;
mod folders;
mod hardware;
mod history;
mod report;
mod routing;
mod setup;
#[cfg(test)]
mod tests;

use audio_toolkit_analysis::{AnalysisError, Measurement, SweepAnalysis};
use audio_toolkit_cpal::devices::{Host, Route};
use audio_toolkit_measurement::{
    CaptureControl, CaptureError, CaptureProgress, Progress, RecordedInput, SweepRecording,
};
pub use audio_toolkit_project::Analysis;
use audio_toolkit_project::{
    AnalysisJob, AnalysisOutcome, MeasurementDetails, MeasurementId, ProjectData, ProjectError,
    Recording, SweepResult,
};
use std::sync::Arc;

#[cfg(test)]
pub use fake::{on_fake_stream_close, FakeInput};
pub use folders::{FolderId, Row};
pub use report::Report;
pub use routing::unique_host;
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
    data: ProjectData,
    sweeps: Vec<SweepRow>,
    selected_ids: Vec<usize>,
    history: history::History,
    folders: folders::Folders,
    selection: Option<usize>,
}

pub struct SweepRow {
    pub id: usize,
    pub folder: FolderId,
    pub color: u32,
    pub hidden: bool,
}

impl SweepRow {
    fn project_position(&self, data: &ProjectData) -> usize {
        data.measurement_position(MeasurementId(self.id)).unwrap()
    }
}

#[derive(Clone, Copy)]
pub struct SweepItem<'a> {
    row: &'a SweepRow,
    pub name: &'a Option<String>,
    pub captured_at: std::time::SystemTime,
    pub details: &'a MeasurementDetails,
    pub recording: &'a Arc<SweepRecording>,
    sweep: &'a SweepResult,
}

impl std::ops::Deref for SweepItem<'_> {
    type Target = SweepRow;
    fn deref(&self) -> &SweepRow {
        self.row
    }
}

impl<'a> SweepItem<'a> {
    pub fn analysis(&self) -> &'a Analysis {
        &self.sweep.analysis
    }

    pub fn measurement(&self) -> Option<&'a Arc<Measurement>> {
        self.sweep.result().filter(|m| !m.impulse().is_empty())
    }

    pub fn input(&self) -> &'a RecordedInput {
        self.recording
            .input(self.sweep.settings.response_input_index)
            .unwrap()
    }

    pub fn can_retry(&self) -> bool {
        self.sweep.can_retry()
    }

    pub fn error(&self) -> Option<&'a AnalysisError> {
        match self.analysis() {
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
    Analyzing,
    Cancelled,
    Failed(Report),
}

impl Project {
    pub fn from_data(data: ProjectData) -> Self {
        let mut project = Self::default();
        for entry in data.measurements() {
            if matches!(entry.source, audio_toolkit_project::Source::Sweep(_)) {
                project.add_sweep_row(entry.id.0);
            }
        }
        project.setup.rate_hz = data.sample_rate();
        project.data = data;
        project
    }

    fn add_sweep_row(&mut self, index: usize) {
        // Every sweep has a visible swatch, including failed analyses.
        let color = audio_toolkit_theme::palette::distinct_color(
            self.sweeps
                .iter()
                .map(|item| (item.color, true))
                .chain(self.deleted_colors()),
        );
        self.sweeps.push(SweepRow {
            id: index,
            folder: FolderId::DEFAULT,
            color,
            hidden: false,
        });
    }

    pub fn is_empty(&self) -> bool {
        self.sweeps.is_empty() && self.folders().len() == 1
    }

    pub fn sweeps(&self) -> &[SweepRow] {
        &self.sweeps
    }

    fn position(&self, id: usize) -> Option<usize> {
        // Sweep rows follow project order, skipping other measurement types.
        let position = self.data.measurement_position(MeasurementId(id))?;
        if self.sweeps.get(position).is_some_and(|row| row.id == id) {
            return Some(position);
        }
        self.sweeps
            .binary_search_by_key(&position, |row| row.project_position(&self.data))
            .ok()
    }

    pub fn details(&self, id: usize) -> Result<&MeasurementDetails, ProjectError> {
        Ok(&self.data.measurement(MeasurementId(id))?.details)
    }

    pub fn sweep(&self, id: usize) -> SweepItem<'_> {
        let row = &self.sweeps[self.position(id).unwrap()];
        let key = MeasurementId(id);
        let entry = self.data.measurement(key).unwrap();
        let sweep = self.data.sweep(key).unwrap();
        SweepItem {
            row,
            name: &entry.name,
            captured_at: self.data.captured_at(sweep.recording).unwrap(),
            details: &entry.details,
            recording: self.data.sweep_audio(key).unwrap(),
            sweep,
        }
    }

    fn sweep_mut(&mut self, id: usize) -> &mut SweepRow {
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

    pub fn selected(&self) -> Option<SweepItem<'_>> {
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
            Some((item.id, item.color, self.sweep(item.id).measurement()?))
        })
    }

    pub fn toggle_visibility(&mut self, index: usize) {
        if self.sweep(index).measurement().is_some() {
            let item = self.sweep_mut(index);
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
                if self.sweep(id).measurement().is_some() {
                    self.sweep_mut(id).hidden = hide;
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
        matches!(self.state, State::Capturing(_) | State::Analyzing)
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
            State::Analyzing => "Analyzing",
            State::Cancelled => "Cancelled",
            State::Failed(report) => return format!("Failed · {}", report.summary),
        }
        .into()
    }

    pub fn confirm_pipewire(&mut self, route: Option<Route>) {
        self.confirmed_pipewire = route.map(|route| (self.setup, route));
    }

    pub fn routing(&self) -> Option<&audio_toolkit_project::AudioRouting> {
        self.data.routing()
    }

    pub fn set_routing(&mut self, routing: audio_toolkit_project::AudioRouting) {
        self.data
            .set_routing(Some(routing))
            .expect("valid setup rate");
    }

    pub fn clear_routed_devices(&mut self) {
        if let Some(mut saved) = self.routing().cloned() {
            saved.input = None;
            saved.output = None;
            self.set_routing(saved);
        }
    }

    pub fn set_project_rate(&mut self, rate_hz: u32) {
        self.data
            .set_sample_rate(rate_hz)
            .expect("valid setup rate");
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
        if self.busy() || !self.setup.supported_rate() {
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
    ) -> Option<AnalysisJob> {
        self.captured_with_budget(result, None)
    }

    fn captured_with_budget(
        &mut self,
        result: Result<Arc<SweepRecording>, Failure>,
        max_fft_points: Option<usize>,
    ) -> Option<AnalysisJob> {
        match result {
            Ok(recording) => {
                let mut settings = SweepAnalysis::new(recording.inputs()[0].channel.index);
                if let Some(limit) = max_fft_points {
                    settings.max_fft_points = limit;
                }
                let source = self.data.add_recording(Recording::Sweep(recording));
                let id = self
                    .data
                    .add_sweep(source, settings)
                    .expect("captured input");
                let index = id.0;
                self.add_sweep_row(index);
                self.select_many(index, vec![index]);
                self.state = State::Analyzing;
                Some(self.data.analysis(id).unwrap())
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

    pub fn retry(&mut self) -> Option<AnalysisJob> {
        if self.busy() {
            return None;
        }
        let index = self.selection?;
        let id = MeasurementId(index);
        self.data.retry(id).ok()?;
        // Solo may have hidden this recording before it had a trace or eye.
        self.sweep_mut(index).hidden = false;
        self.state = State::Analyzing;
        Some(self.data.analysis(id).unwrap())
    }

    pub fn analyzed(&mut self, outcome: AnalysisOutcome) {
        if matches!(self.state, State::Analyzing) && self.data.finish(outcome).is_ok() {
            self.state = State::Idle;
        }
    }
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
