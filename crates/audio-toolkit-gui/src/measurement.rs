mod audio_setup;
mod footer;
mod header;
mod inspector;
mod pane;
mod panel;
mod project;
mod title_bar;
mod traces;

#[cfg(all(test, debug_assertions))]
mod tests;

use crate::capture::{analyze, capture_status, Project, Setup};
use audio_toolkit_audio_ui::{LevelMeters, CLIPPING_TOOLTIP};
use audio_toolkit_measurement::Progress;
use audio_toolkit_shell::{self as shell, TitleBar, Workspace, WorkspaceHost};
use audio_toolkit_tiling::{surface, Host, OpenMenu, TileId, Viewport};
use audio_toolkit_ui::{Linear, OpenDropdown, SliderDrag};
use gpui::{div, prelude::*, Context, Entity, FocusHandle, KeyBinding, KeyDownEvent, Window};
use pane::View;

pub(crate) struct MeasurementWorkspace {
    focus: FocusHandle,
    workspace: Workspace<View>,
    title: TitleBar,
    menu: Option<OpenMenu>,
    show_shortcuts: bool,
    project: Project,
    meters: Entity<LevelMeters>,
    meter_setup: Setup,
    measurements_collapsed: bool,
    audio: audio_setup::Discovery,
    dropdown: Option<(TileId, OpenDropdown)>,
    drag: Option<SliderDrag<Linear>>,
    cursor_hz: f32,
    pinned: bool,
}

impl MeasurementWorkspace {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        audio_toolkit_theme::load_fonts(cx);
        audio_toolkit_ui::init(cx);
        let workspace = Workspace::new(None, [("Measurement", pane::layout())]);
        window.set_window_title(&workspace.title());
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        // A sweep can finish while a transient control such as Stop has focus.
        cx.on_focus_lost(window, |_, window, cx| {
            if let Some(target) = window.focus_lost_restore_target(cx) {
                target.focus(window, cx);
            }
        })
        .detach();
        cx.bind_keys([
            KeyBinding::new(
                "cmd-z",
                shell::UndoLayout,
                Some("Measurement && !TitleMenu"),
            ),
            KeyBinding::new(
                "ctrl-z",
                shell::UndoLayout,
                Some("Measurement && !TitleMenu"),
            ),
        ]);
        cx.observe_window_bounds(window, |this, window, cx| {
            this.audio.menu = None;
            let dragging = this.tiling_mut().cancel_drag();
            if dragging || this.menu.is_some() || this.dropdown.is_some() || this.drag.is_some() {
                this.dismiss_menu();
                window.focus(&this.focus, cx);
                cx.notify();
            }
        })
        .detach();

        let project = Project::default();
        Self {
            focus,
            workspace,
            title: TitleBar::new(window, cx),
            menu: None,
            show_shortcuts: true,
            meters: cx.new(|cx| LevelMeters::new(&[project.setup().input], cx)),
            meter_setup: project.setup(),
            project,
            measurements_collapsed: false,
            audio: audio_setup::Discovery::default(),
            dropdown: None,
            drag: None,
            cursor_hz: 1600.,
            pinned: true,
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "c" if matches!(
                self.project.setup().devices,
                crate::capture::Devices::Fake(_)
            ) && !event.is_held
                && !event.keystroke.modifiers.modified()
                && self.drag.is_none()
                && !self.tiling().dragging() =>
            {
                self.capture(cx);
            }
            "escape" if !event.is_held => {
                if let Some(drag) = self.drag.take() {
                    self.set_level(drag.original());
                    cx.notify();
                } else if self.tiling_mut().cancel_drag() {
                    cx.notify();
                } else if self.project.can_stop() {
                    self.stop_sweep(cx);
                } else if self.tiling_mut().restore() {
                    cx.notify();
                }
            }
            "tab" if event.is_held => {}
            "tab" if event.keystroke.modifiers.shift => window.focus_prev(cx),
            "tab" => window.focus_next(cx),
            _ => return,
        }
        window.prevent_default();
        cx.stop_propagation();
    }

    fn stop_sweep(&self, cx: &mut Context<Self>) {
        self.project.stop();
        cx.notify();
    }

    fn capture(&mut self, cx: &mut Context<Self>) {
        if self.audio.scanning_hardware(self.project.setup()) {
            return;
        }
        let Some(job) = self.project.start(&self.audio.hosts) else {
            return;
        };
        self.meters.update(cx, |meters, cx| meters.reset(cx));
        self.dropdown = None;
        self.drag = None;
        cx.notify();

        // Let interaction tests stop a queued sweep before the fake consumes
        // all its blocks in a single turn of GPUI's deterministic executor.
        #[cfg(test)]
        let start = cx
            .background_executor()
            .timer(std::time::Duration::from_millis(1));
        let capture = cx.background_spawn(async move {
            #[cfg(test)]
            start.await;
            job.run(|delay| {
                if !cfg!(test) {
                    std::thread::sleep(delay);
                }
            })
        });
        cx.spawn(async move |this, cx| {
            let result = capture.await;
            let _ = this.update(cx, |this, cx| {
                // The worker can finish between frames, including a hit in the last block.
                this.update_levels(cx);
                if let Some(recording) = this.project.captured(result) {
                    this.measurements_collapsed = false;
                    Self::run_analysis(recording, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn update_levels(&mut self, cx: &mut Context<Self>) -> Option<Progress> {
        let setup = self.project.setup();
        if !setup.same_input(self.meter_setup) {
            self.meter_setup = setup;
            self.meters = cx.new(|cx| LevelMeters::new(&[setup.input], cx));
        }

        let progress = self.project.capture_progress()?;
        // The final snapshot still carries Clip hits, but its peaks are no longer live.
        let live_peak = |peak| match progress.progress {
            Progress::Recording { .. } => peak,
            _ => Default::default(),
        };
        self.meters.update(cx, |meters, cx| {
            meters.set_playback(live_peak(progress.playback), cx);
            for (ordinal, input) in progress.inputs.iter().enumerate() {
                meters.set_input(ordinal, live_peak(input.peak), input.full_scale_blocks, cx);
            }
        });
        Some(progress.progress)
    }

    fn retry_analysis(&mut self, cx: &mut Context<Self>) {
        if let Some(recording) = self.project.retry() {
            self.dismiss_menu();
            Self::run_analysis(recording, cx);
            cx.notify();
        }
    }

    fn run_analysis(
        recording: std::sync::Arc<audio_toolkit_measurement::SweepRecording>,
        cx: &mut Context<Self>,
    ) {
        let analysis = cx.background_spawn(async move { analyze(&recording) });
        cx.spawn(async move |this, cx| {
            let result = analysis.await;
            let _ = this.update(cx, |this, cx| {
                this.project.analyzed(result);
                cx.notify();
            });
        })
        .detach();
    }
}

impl Drop for MeasurementWorkspace {
    fn drop(&mut self) {
        self.project.stop();
    }
}

impl Render for MeasurementWorkspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let size = window.viewport_size();
        let viewport = Viewport {
            width: size.width.into(),
            height: size.height.into(),
            top: shell::TITLE_BAR_HEIGHT,
            bottom: shell::FOOTER_HEIGHT,
        };

        let progress = self.update_levels(cx);
        if progress.is_some_and(|p| p.can_stop()) {
            window.request_animation_frame();
        }
        let activity = self
            .project
            .busy()
            .then(|| progress.map_or_else(|| self.project.status(), capture_status));
        let root = shell::root(div());
        let root = if let Some(drag) = self.drag {
            drag.track(root, cx, Self::set_level, |this| this.drag = None)
        } else {
            root
        };

        let mut inspector_visible = false;
        let mut project_visible = false;
        let tiles = surface(
            self,
            viewport,
            |panes| {
                project_visible = panes.iter().any(|(tile, _)| tile.pane == View::Project);
                inspector_visible = panes.iter().any(|(tile, _)| tile.pane == View::Inspector);
                div()
            },
            window,
            cx,
        );
        self.bind_workspace_actions(root, cx)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &title_bar::ToggleShortcuts, _, cx| {
                this.show_shortcuts = !this.show_shortcuts;
                cx.notify();
            }))
            .when(
                self.menu.is_none() && self.dropdown.is_none() && !self.title.is_editing(),
                |root| {
                    root.key_context("Measurement")
                        .on_key_down(cx.listener(Self::key_down))
                },
            )
            .child(self.titlebar(true, window, cx))
            .child(tiles.when_some(self.menu.as_ref(), |s, menu| s.child(menu.view.clone())))
            .child(self.footer(inspector_visible, project_visible, activity, cx))
    }
}
