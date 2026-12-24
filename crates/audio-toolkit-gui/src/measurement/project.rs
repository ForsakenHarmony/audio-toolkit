mod preview;
mod recovery;
mod waveform;

use super::MeasurementWorkspace;
use crate::capture::{Analysis, SweepItem};
use audio_toolkit_analysis::AnalysisError;
use audio_toolkit_audio_ui::impulse_peak_readout;
use audio_toolkit_theme::{ui, THEME};
use audio_toolkit_tiling::{Rect, TileId};
use audio_toolkit_ui::{
    dim_tree_content, selection_tree, tooltip_label, tree_action, tree_actions, tree_header,
    tree_item, tree_row, tree_value, visibility_toggle, TREE_GUTTER, TREE_VALUE_GAP,
    VISIBILITY_WIDTH,
};
use gpui::{div, prelude::*, rgb, Context, Div};

fn peak_gap(compact: bool) -> f32 {
    if compact {
        1.
    } else {
        TREE_VALUE_GAP
    }
}

pub(super) fn sweep_name(index: usize) -> String {
    format!("Sweep {}", index + 1)
}

impl MeasurementWorkspace {
    fn select_sweep(&mut self, index: usize, cx: &mut Context<Self>) {
        self.project.select(index);
        cx.notify();
    }

    pub(super) fn project_tree(&self, tile: TileId, rect: Rect, cx: &mut Context<Self>) -> Div {
        // Leave room for the sweep number even with both a rate and an input warning.
        let compact = rect.w < 230.;
        let headings = rect.h >= 100.;
        let sweeps = self.project.sweeps();
        let tree = if sweeps.is_empty() {
            div()
                .p(ui(7.))
                .text_color(rgb(THEME.colors.muted))
                .child("No sweeps yet")
                .into_any_element()
        } else {
            let rows = (!self.measurements_collapsed).then(|| {
                sweeps
                    .iter()
                    .enumerate()
                    .map(|(index, item)| self.sweep_row(tile, index, item, compact, cx))
                    .collect::<Vec<_>>()
            });
            selection_tree(
                "Measurements",
                rect.h - if headings { 18. } else { 0. },
                self.project
                    .selection()
                    .map(|i| (i, matches!(sweeps[i].analysis, Analysis::Failed(_)))),
                rows,
                Self::select_sweep,
                |this, cx| {
                    this.measurements_collapsed = !this.measurements_collapsed;
                    cx.notify();
                },
                cx,
            )
            .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .size_full()
            .when(headings, |s| {
                s.child(
                    tree_header(TREE_GUTTER, peak_gap(compact))
                        .child(if compact { "ID" } else { "Name" })
                        .child(div().debug_selector(|| "peak-heading".into()).child("Peak")),
                )
            })
            .child(tree)
            .when(!sweeps.is_empty(), |s| {
                s.child(
                    tree_actions()
                        .child(
                            tree_action("solo", "Solo")
                                .disabled(self.project.measurement().is_none())
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.project.solo();
                                    cx.notify();
                                })),
                        )
                        .child(
                            tree_action("show-all", "Show all")
                                .disabled(!sweeps.iter().any(|item| item.measurement().is_some()))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.project.show_all();
                                    cx.notify();
                                })),
                        ),
                )
            })
    }

    fn sweep_row(
        &self,
        tile: TileId,
        index: usize,
        item: &SweepItem,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let number = index + 1;
        let name = sweep_name(index);
        let selected = self.project.selection() == Some(index);
        let input = item.input();
        let rate = item.recording.streams().input.rate_hz;
        let status = match &item.analysis {
            Analysis::Pending => "Analyzing".into(),
            Analysis::Failed(AnalysisError::Truncated) => "Short tail".into(),
            Analysis::Failed(_) => "Failed".into(),
            Analysis::Complete(m) => {
                impulse_peak_readout(m.impulse_peak().map(|peak| peak.seconds))
            }
        };
        let has_traces = item.measurement().is_some();
        let dim = |s: Div| s.when(has_traces && item.hidden, dim_tree_content);
        let row = tree_item(
            ("sweep", index),
            format!("{name}, {status}"),
            selected,
            selected,
            peak_gap(compact),
        )
        .debug_selector(move || format!("sweep-{number}"))
        .when(compact, |row| {
            row.pl(ui(1.)).gap(ui(1.)).text_size(ui(THEME.font.caption))
        })
        .on_click(cx.listener(move |this, _, _, cx| this.select_sweep(index, cx)))
        .child(dim(div()
            .w(ui(4.))
            .h(ui(12.))
            .flex_none()
            .bg(rgb(item.color))))
        .child(dim(if compact {
            let id = format!("#{number}");
            div()
                .flex_grow(1.)
                .flex_shrink_0()
                .child(id.clone())
                .debug_selector(move || id)
        } else {
            div().flex_1().min_w_0().truncate().child(name.clone())
        }))
        .when(rate != self.project.setup().rate_hz(), |row| {
            let rate = format!("{} kHz", rate as f64 / 1000.);
            let marker = div()
                .debug_selector(move || format!("rate-mismatch-{number}"))
                .text_color(rgb(THEME.colors.accent));
            row.child(if compact {
                marker.child(tooltip_label(
                    "recorded-rate",
                    "●",
                    format!("Recorded at {rate}"),
                ))
            } else {
                marker.child(rate)
            })
        })
        .when(input.reached_full_scale, |row| {
            row.child(tooltip_label(
                "input-warning",
                div().text_color(rgb(THEME.plot.reference)).child("⚠"),
                super::CLIPPING_TOOLTIP,
            ))
        })
        .child(
            tree_value(if compact { 45. } else { 60. })
                .map(dim)
                .debug_selector(move || format!("status-{number}"))
                .when(compact, |s| s.text_size(ui(THEME.font.small)))
                .when(matches!(item.analysis, Analysis::Failed(_)), |s| {
                    s.text_color(rgb(THEME.plot.reference))
                })
                .child(status),
        );
        let row = tree_row(index.is_multiple_of(2), selected)
            .child(row)
            .when(has_traces, |row| {
                row.child(visibility_toggle(
                    number,
                    &name,
                    !item.hidden,
                    cx.listener(move |this, _, _, cx| {
                        this.project.toggle_visibility(index);
                        cx.notify();
                    }),
                ))
            })
            .when(!has_traces, |row| row.pr(ui(VISIBILITY_WIDTH)));
        match &item.analysis {
            Analysis::Failed(error) if selected => div()
                .child(row)
                .child(self.recovery_row(tile, index, item, error, compact, cx)),
            _ => row,
        }
    }
}
