use super::{preview::RecordingPreview, MeasurementWorkspace, SweepItem};
use audio_toolkit_analysis::AnalysisError;
use audio_toolkit_theme::{ui, THEME};
use audio_toolkit_tiling::{Host, TileId};
use audio_toolkit_ui::{button, tree_row};
use gpui::{div, prelude::*, rgb, Context, Div};

impl MeasurementWorkspace {
    pub(super) fn recovery_row(
        &self,
        tile: TileId,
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
        tree_row(false, true)
            .debug_selector(|| "sweep-recovery".into())
            .bg(rgb(THEME.colors.highlight()).opacity(0.65))
            .pl(ui(5.))
            .pr(ui(3.))
            .gap(ui(if compact { 3. } else { 5. }))
            .text_size(ui(THEME.font.compact))
            .text_color(rgb(THEME.colors.label))
            .when(!compact, |s| {
                s.child(div().text_color(rgb(THEME.colors.muted)).child("└"))
            })
            .child(RecordingPreview {
                index,
                disabled: self.project.can_stop(),
                // Popover consumes the mouse-down normally handled by the tile frame.
                on_open_change: cx.listener(move |this, open: &bool, _, cx| {
                    if *open {
                        this.tiling_mut().focus(tile);
                        cx.notify();
                    }
                }),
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
            .when(item.can_retry(), |s| {
                s.child(
                    button(
                        "retry-analysis",
                        if compact { "Retry" } else { "Retry analysis" },
                    )
                    .accessibility_label("Retry analysis")
                    .h(ui(16.))
                    .flex_none()
                    .px(ui(4.))
                    .bg(rgb(THEME.colors.highlight()))
                    .text_color(rgb(THEME.colors.accent))
                    .disabled(self.project.busy())
                    .on_click(cx.listener(|this, _, _, cx| this.retry_analysis(cx))),
                )
            })
    }
}
