use super::MeasurementWorkspace;
use crate::capture::{Analysis, SweepItem};
use audio_toolkit_theme::THEME;
use audio_toolkit_ui::{selection_tree, tooltip_label, tree_header, tree_item, tree_row};
use gpui::{div, prelude::*, px, rgb, Context, Div};

impl MeasurementWorkspace {
    fn select_sweep(&mut self, index: usize, cx: &mut Context<Self>) {
        self.project.select(index);
        self.tree_scroll.scroll_to_item(index);
        cx.notify();
    }

    pub(super) fn project_tree(&self, cx: &mut Context<Self>) -> Div {
        let sweeps = self.project.sweeps();
        let tree = selection_tree(
            "sweeps",
            "Project sweeps",
            sweeps.len(),
            self.project.selection(),
            &self.tree_scroll,
            Self::select_sweep,
            cx,
        )
        .children(
            sweeps
                .iter()
                .enumerate()
                .map(|(index, item)| self.sweep_row(index, item, cx)),
        )
        .when(sweeps.is_empty(), |tree| {
            tree.child(
                div()
                    .p(px(7.))
                    .text_color(rgb(THEME.colors.muted))
                    .child("No sweeps yet"),
            )
        });
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(tree_header().child("Name").child("Peak"))
            .child(tree)
    }

    fn sweep_row(&self, index: usize, item: &SweepItem, cx: &mut Context<Self>) -> Div {
        let number = index + 1;
        let name = format!("Sweep {number}");
        let selected = self.project.selection() == Some(index);
        let input = &item.recording.inputs()[0];
        let rate = item.recording.streams().input.rate_hz;
        let status = match &item.analysis {
            Analysis::Pending => "Analyzing".into(),
            Analysis::Failed(_) if input.truncated => "Short tail".into(),
            Analysis::Failed(_) => "Failed".into(),
            Analysis::Complete(m) => m.impulse_peak().map_or_else(
                || "—".into(),
                |peak| format!("{:.2} ms", peak.seconds * 1000.),
            ),
        };
        let row = tree_item(("sweep", index), format!("{name}, {status}"), selected)
            .when(selected, |row| row.aria_active_descendant())
            .debug_selector(move || format!("sweep-{number}"))
            .on_click(cx.listener(move |this, _, _, cx| this.select_sweep(index, cx)))
            .child(
                div()
                    .w(px(4.))
                    .h(px(12.))
                    .flex_none()
                    .bg(rgb(THEME.colors.signal)),
            )
            .child(div().flex_1().min_w_0().truncate().child(name))
            .when(rate != self.project.setup.rate_hz(), |row| {
                row.child(
                    div()
                        .debug_selector(move || format!("rate-mismatch-{number}"))
                        .text_color(rgb(THEME.colors.accent))
                        .child(format!("{} kHz", rate as f64 / 1000.)),
                )
            })
            .when(input.reached_full_scale, |row| {
                row.child(tooltip_label(
                    "input-warning",
                    div().text_color(rgb(THEME.plot.reference)).child("⚠"),
                    "Possible input clipping",
                ))
            })
            .child(
                div()
                    .w(px(60.))
                    .flex_none()
                    .border_l_1()
                    .border_color(rgb(THEME.colors.base))
                    .text_size(px(THEME.font.compact))
                    .text_right()
                    .when(matches!(item.analysis, Analysis::Failed(_)), |s| {
                        s.text_color(rgb(THEME.plot.reference))
                    })
                    .child(status),
            );
        tree_row(index.is_multiple_of(2), selected).child(row)
    }
}
