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
        let status = self.project.status();
        let can_stop = self.project.can_stop();
        shell::footer(active.map_or("No tiles", Pane::name))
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
            .child(div().flex_1())
            .when(self.project.latest.is_some(), |row| {
                row.child(
                    div()
                        .id("calibration")
                        .debug_selector(|| "calibration".into())
                        .child("Level & timing uncalibrated")
                        .tooltip(|_, cx| cx.new(|_| CalibrationDetails).into()),
                )
            })
            .children(shell::layout_buttons(self.workspace.tiling().can_undo()))
            .child("Fake audio")
            .child(div().w(px(1.)).h(px(13.)).bg(rgb(THEME.colors.border)))
            .child(
                shell::status(status.clone())
                    .debug_selector(move || status)
                    .when(self.project.failed(), |s| s.min_w_0().truncate())
                    .when(can_stop, |s| s.w(px(155.)).flex_none()),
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
