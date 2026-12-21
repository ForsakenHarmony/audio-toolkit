use super::{MeasurementWorkspace, View};
use audio_toolkit_shell as shell;
use audio_toolkit_tiling::Pane;
use audio_toolkit_ui::tooltip_label;
use gpui::{div, prelude::*, Context, Div};

impl MeasurementWorkspace {
    pub(super) fn footer(&self, cx: &mut Context<Self>) -> Div {
        let layout = self.workspace.layout();
        let active = layout.active().map(|tile| tile.pane);
        shell::footer(active.map_or("No tiles", Pane::name))
            .when(
                self.show_shortcuts
                    && active.is_some()
                    && !self.project.busy()
                    && !self.project.failed(),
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
                    .child(shell::shortcut("C", "Capture sweep"))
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
            .when(self.project.failed(), |row| {
                row.child(
                    shell::status(self.project.status())
                        .id("capture-error")
                        .debug_selector(|| "capture-error".into())
                        .role(gpui::Role::Alert)
                        .min_w_0()
                        .truncate(),
                )
            })
            .child(div().flex_1())
            .when(self.project.latest.is_some(), |row| {
                row.child(tooltip_label(
                    "calibration",
                    "Level & timing uncalibrated",
                    "Magnitude is relative to the digital sweep. Device latency can shift the impulse peak.",
                ))
            })
            .child(match self.project.setup.devices {
                crate::capture::Devices::Fake(_) => "Fake audio",
                crate::capture::Devices::Hardware(_) => "Hardware",
            })
            .child(shell::footer_divider())
            .children(shell::layout_buttons(self.workspace.tiling().can_undo()))
            .when(self.project.busy(), |row| {
                row.child(shell::centered_status("capture-activity", self.project.status()))
            })
    }
}
