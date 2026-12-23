use super::{preview::RecordingPreview, MeasurementWorkspace, SweepItem};
use audio_toolkit_analysis::AnalysisError;
use audio_toolkit_theme::THEME;
use audio_toolkit_ui::{button, tree_row};
use gpui::{div, prelude::*, px, rgb, Context, Div};

impl MeasurementWorkspace {
    pub(super) fn recovery_row(
        &self,
        index: usize,
        item: &SweepItem,
        error: &AnalysisError,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let (reason, short) = match error {
            AnalysisError::Truncated => ("Increase tail and recapture", "Longer tail"),
            AnalysisError::NonFinite => ("Invalid input samples", "Invalid input"),
            AnalysisError::NonFinitePlayback => ("Invalid playback samples", "Playback"),
            AnalysisError::MissingInput(_) => ("Input not recorded", "No input"),
            AnalysisError::FftLimit { .. } => ("FFT limit", "FFT"),
        };
        let retry = item.can_retry() && self.project.capture_error().is_none();
        tree_row(false, true)
            .debug_selector(|| "sweep-recovery".into())
            .bg(rgb(THEME.colors.highlight()).opacity(0.65))
            .pl(px(5.))
            .pr(px(3.))
            .gap(px(if compact { 3. } else { 5. }))
            .text_size(px(THEME.font.compact))
            .text_color(rgb(THEME.colors.label))
            .when(!compact, |s| {
                s.child(div().text_color(rgb(THEME.colors.muted)).child("└"))
            })
            .child(RecordingPreview {
                index,
                recording: item.recording.clone(),
                message: item.failure_message(error),
                width: if compact { 36. } else { 63. },
            })
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .truncate()
                    .child(if compact { short } else { reason }),
            )
            .when(retry, |s| {
                s.child(
                    button(
                        "retry-analysis",
                        if compact { "Retry" } else { "Retry analysis" },
                    )
                    .accessibility_label("Retry analysis")
                    .h(px(16.))
                    .flex_none()
                    .px(px(4.))
                    .bg(rgb(THEME.colors.highlight()))
                    .text_color(rgb(THEME.colors.accent))
                    .disabled(self.project.busy())
                    .on_click(cx.listener(|this, _, _, cx| this.retry_analysis(cx))),
                )
            })
    }
}
