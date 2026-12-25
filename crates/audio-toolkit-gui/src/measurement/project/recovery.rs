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
        let reason = match (compact, error) {
            (true, AnalysisError::Truncated) => "Longer tail",
            (true, AnalysisError::NonFinite) => "Invalid input",
            (true, AnalysisError::NonFinitePlayback) => "Playback",
            (true, AnalysisError::MissingInput(_)) => "No input",
            (true, AnalysisError::FftLimit { .. }) => "FFT",
            (false, AnalysisError::Truncated) => "Increase tail and recapture",
            (false, _) => SweepItem::analysis_reason(error),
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
                name: self.project.label(index),
                disabled: self.project.can_stop(),
                // Popover consumes the mouse-down normally handled by the tile frame.
                on_open_change: cx.listener(move |this, open: &bool, _, cx| {
                    if *open {
                        this.tiling_mut().focus(tile);
                        cx.notify();
                    }
                }),
                channel: item.input().channel.index,
                recording: item.recording.clone(),
                message: item.failure_message(error),
                width: if compact { 36. } else { 63. },
            })
            .child(div().min_w_0().flex_1().truncate().child(reason))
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
