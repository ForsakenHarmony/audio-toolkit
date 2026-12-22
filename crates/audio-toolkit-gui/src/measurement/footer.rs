mod calibration;

use super::{MeasurementWorkspace, View};
use audio_toolkit_shell as shell;
use audio_toolkit_theme::THEME;
use audio_toolkit_tiling::Pane;
use audio_toolkit_ui::button;
use calibration::CalibrationDetails;
use gpui::{div, prelude::*, px, rgb, Context, Div};

impl MeasurementWorkspace {
    pub(super) fn footer(&self, cx: &mut Context<Self>) -> Div {
        let layout = self.workspace.layout();
        let active = layout.active().map(|tile| tile.pane);
        shell::footer(active.map_or("No tiles", Pane::name))
            .relative()
            .when(
                self.show_shortcuts && active.is_some() && !self.project.failed(),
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
                row.child(
                    div()
                        .id("calibration")
                        .debug_selector(|| "calibration".into())
                        .role(gpui::Role::Label)
                        .aria_description(CalibrationDetails::DESCRIPTION)
                        .child("Level & timing uncalibrated")
                        .tooltip(|_, cx| cx.new(|_| CalibrationDetails).into()),
                )
            })
            .child("Fake audio")
            .child(div().w(px(1.)).h(px(13.)).bg(rgb(THEME.colors.border)))
            .children(shell::layout_buttons(self.workspace.tiling().can_undo()))
            .when(self.project.busy(), |row| {
                row.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(self.capture_activity(cx)),
                )
            })
    }

    fn capture_activity(&self, cx: &mut Context<Self>) -> Div {
        let status = self.project.status();
        let can_stop = self.project.can_stop();
        div()
            .debug_selector(|| "capture-activity".into())
            .flex()
            .items_center()
            .gap(px(10.))
            .child(
                shell::status(status.clone())
                    .id("capture-status")
                    .debug_selector(move || status)
                    .role(gpui::Role::Status)
                    // Keep Stop in place as the percentage changes.
                    .when(can_stop, |s| s.w(px(155.)).text_right()),
            )
            .when(can_stop, |row| {
                row.child(button("stop", "Stop").w(px(54.)).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.project.stop();
                        cx.notify();
                    },
                )))
            })
    }
}
