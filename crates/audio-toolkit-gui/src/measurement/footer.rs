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
        width: f32,
        inspector_visible: bool,
        project_visible: bool,
        activity: Option<String>,
        cx: &mut Context<Self>,
    ) -> Div {
        let layout = self.workspace.layout();
        let active = layout.active().map(|tile| tile.pane);
        let fake = matches!(self.project.setup().devices, Devices::Fake(_));
        let capture_error = self.project.capture_error();
        let cancelled = self.project.cancelled();
        let fallback = self
            .project
            .selected()
            .filter(|_| !self.project.busy() && capture_error.is_none());
        let retry = (!project_visible || self.selected_collapsed())
            && fallback.is_some_and(|item| item.can_retry());
        let error = capture_error.cloned().or_else(|| {
            fallback
                .filter(|_| !inspector_visible || retry)
                .and_then(|item| {
                    let name = self.project.label(item.id);
                    item.analysis_report(&name)
                })
        });
        let owner = super::AudioAccess::other_project(cx);
        // The tile header and title bar already show the active pane and device.
        let crowded = width < 850. && owner.is_some() && error.is_some();
        let show_status = owner.is_some() || activity.is_some() || cancelled || error.is_some();
        let center = shell::footer_group()
            .min_w_0()
            .when_some(owner, |row, name| {
                let label = format!("Audio in use by {name}");
                row.child(
                    shell::footer_status("audio-owner", label.clone())
                        .max_w(ui(if error.is_some() { 160. } else { 300. }))
                        .id("owner-tooltip")
                        .tooltip(audio_toolkit_ui::tooltip("audio-owner", label)),
                )
            })
            .when_some(activity, |row, label| {
                row.child(shell::footer_status("capture-activity", label))
            })
            .when(cancelled, |row| {
                row.child(shell::footer_status(
                    "capture-cancelled",
                    "Sweep cancelled".into(),
                ))
            })
            .when_some(error, |row, report| {
                row.child(shell::footer_alert(
                    "capture-error",
                    report.summary,
                    report.details,
                ))
            })
            .when(retry, |row| {
                row.child(
                    audio_toolkit_ui::button("retry-analysis", "Retry analysis")
                        .on_click(cx.listener(|this, _, _, cx| this.retry_analysis(cx))),
                )
            });

        // Keep Stop in place when closing a tile changes the active pane's name.
        let label = div()
            .when(self.project.can_stop(), |label| label.min_w(ui(76.)))
            .child(active.map_or("No tiles", Pane::name));
        let left = shell::footer_group()
            .child(shell::footer_label(label))
            .when(
                self.title.show_shortcuts && active.is_some() && !show_status,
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
                    .when(
                        fake && !self.audio.routing_pending()
                            && self.project.setup().supported_rate(),
                        |row| row.child(shell::shortcut("C", "Capture sweep")),
                    )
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
            });
        let right = shell::footer_group()
            .justify_end()
            .when(!self.project.sweeps().is_empty(), |row| {
                row.child(tooltip_label(
                    "calibration",
                    "Level & timing uncalibrated",
                    "Magnitude is relative to the digital sweep. Device latency can shift the impulse peak.",
                ))
            })
            .when(!crowded, |row| {
                row.child(if fake { "Fake audio" } else { "Hardware" })
            });

        // Equal side columns center the result until the controls need more room.
        shell::footer()
            .when(!crowded, |row| row.child(left.flex_1()))
            .when(show_status, |row| row.child(center))
            .child(right.flex_1())
    }
}
