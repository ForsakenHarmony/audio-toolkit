use super::{MeasurementWorkspace, View};
use crate::capture::Devices;
use audio_toolkit_shell as shell;
use audio_toolkit_theme::ui;
use audio_toolkit_tiling::Pane;
use audio_toolkit_ui::tooltip_label;
use gpui::{div, prelude::*, Context, Div};

impl MeasurementWorkspace {
    pub(super) fn footer(
        &self,
        inspector_visible: bool,
        project_visible: bool,
        activity: Option<String>,
        cx: &mut Context<Self>,
    ) -> Div {
        let layout = self.workspace.layout();
        let active = layout.active().map(|tile| tile.pane);
        let fake = matches!(self.project.setup().devices, Devices::Fake(_));
        let capture_error = self.project.capture_error();
        let fallback = self
            .project
            .selected()
            .filter(|_| !self.project.busy() && capture_error.is_none());
        let retry = (!project_visible || self.measurements_collapsed)
            && fallback.is_some_and(|item| item.can_retry());
        let error = capture_error.map(str::to_owned).or_else(|| {
            fallback
                .filter(|_| !inspector_visible || retry)
                .and_then(|item| item.error())
        });
        // Keep Stop in place when closing a tile changes the active pane's name.
        let label = div()
            .when(self.project.can_stop(), |label| label.min_w(ui(76.)))
            .child(active.map_or("No tiles", Pane::name));
        shell::footer(label)
            .when(
                self.title.show_shortcuts
                    && active.is_some()
                    && !self.project.busy()
                    && error.is_none(),
                |row| {
                    row.when(layout.maximized().is_some(), |row| {
                        row.child(shell::shortcut("Esc", "Restore tile"))
                    })
                    .when(layout.maximized().is_none(), |row| {
                        row.when(layout.has_multiple_tiles(), |row| {
                            row.child(shell::shortcut("Drag", "Dock tile"))
                        })
                        .child(shell::shortcut("Alt-drag", "Copy tile"))
                    })
                    .when(fake, |row| row.child(shell::shortcut("C", "Capture sweep")))
                    .when(active == Some(View::Magnitude), |row| {
                        row.child(shell::shortcut(
                            "Click",
                            if self.pinned {
                                "Unpin cursor"
                            } else {
                                "Pin cursor"
                            },
                        ))
                    })
                },
            )
            .when(self.project.can_stop(), |row| {
                row.child(
                    shell::shortcut_action("stop", "Escape", "Stop sweep")
                        .on_click(cx.listener(|this, _, _, cx| this.stop_sweep(cx))),
                )
            })
            .when_some(error, |row, message| {
                row.child(
                    shell::status(format!("Failed · {message}"))
                        .id("capture-error")
                        .debug_selector(|| "capture-error".into())
                        .role(gpui::Role::Alert)
                        .tooltip(audio_toolkit_ui::tooltip("capture-error", message))
                        .min_w_0()
                        .truncate(),
                )
            })
            .when(retry, |row| {
                row.child(
                    audio_toolkit_ui::button("retry-analysis", "Retry analysis")
                        .on_click(cx.listener(|this, _, _, cx| this.retry_analysis(cx))),
                )
            })
            .child(div().flex_1())
            .when(!self.project.sweeps().is_empty(), |row| {
                row.child(tooltip_label(
                    "calibration",
                    "Level & timing uncalibrated",
                    "Magnitude is relative to the digital sweep. Device latency can shift the impulse peak.",
                ))
            })
            .child(if fake { "Fake audio" } else { "Hardware" })
            .when_some(activity, |row, label| {
                row.child(shell::centered_status("capture-activity", label))
            })
    }
}
