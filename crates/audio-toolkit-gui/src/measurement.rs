mod audio_access;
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

use crate::capture::{capture_status, Project, Setup};
use audio_access::AudioAccess;
use audio_toolkit_audio_ui::{LevelMeters, CLIPPING_TOOLTIP};
use audio_toolkit_measurement::Progress;
use audio_toolkit_shell::{self as shell, TitleBar, Workspace, WorkspaceHost};
use audio_toolkit_tiling::{surface, Host, OpenMenu, TileId, Viewport};
use audio_toolkit_ui::{Linear, OpenDropdown, SliderDrag, TreeDrag};
use gpui::{div, prelude::*, Context, Entity, FocusHandle, KeyDownEvent, Window};
use pane::View;

pub(crate) struct MeasurementWorkspace {
    focus: FocusHandle,
    close: shell::CloseHandler,
    closing: Option<gpui::AnyWindowHandle>,
    workspace: Workspace<View>,
    title: TitleBar,
    menu: Option<OpenMenu>,
    project: Project,
    meters: Entity<LevelMeters>,
    meter_setup: Setup,
    tree: project::ProjectTree,
    details: inspector::Details,
    audio: audio_setup::Discovery,
    dropdown: Option<(TileId, OpenDropdown)>,
    drag: Option<SliderDrag<Linear>>,
    cursor_hz: f32,
    pinned: bool,
}

impl MeasurementWorkspace {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::from_project(window, cx, None)
    }

    pub fn from_project(
        window: &mut Window,
        cx: &mut Context<Self>,
        data: Option<audio_toolkit_project::ProjectData>,
    ) -> Self {
        crate::init(cx);
        let id = cx.entity_id();
        let windows = cx.global_mut::<crate::ProjectWindows>();
        windows.count += 1;
        let name = windows.label(id, &format!("Untitled {}", windows.count));
        cx.on_release(move |_, cx| {
            cx.global_mut::<crate::ProjectWindows>().labels.remove(&id);
        })
        .detach();
        cx.observe_global::<crate::ProjectWindows>(|_, cx| cx.notify())
            .detach();
        cx.default_global::<AudioAccess>();
        cx.observe_global::<AudioAccess>(Self::audio_access_changed)
            .detach();

        let mut workspace = Workspace::new(None, [("Measurement", pane::layout())]);
        workspace.set_project_label(name);
        window.set_window_title(&workspace.title());
        let focus = shell::workspace_focus(window, cx);

        let new_project = data.is_none();
        let project = Project::from_data(data.unwrap_or_default());
        let mut view = Self {
            focus,
            close: shell::CloseHandler::new(window, cx, Self::should_close),
            closing: None,
            workspace,
            title: TitleBar::new(cx),
            menu: None,
            meters: cx.new(|cx| LevelMeters::new(&[project.setup().input], cx)),
            meter_setup: project.setup(),
            project,
            tree: Default::default(),
            details: Default::default(),
            audio: audio_setup::Discovery::default(),
            dropdown: None,
            drag: None,
            cursor_hz: 1600.,
            pinned: true,
        };
        if new_project || view.project.routing().is_some() {
            view.initialize_routing(cx);
        }
        view
    }

    fn should_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if TreeDrag::active_in(window, cx) {
            cx.stop_active_drag(window);
        }
        if self.project.capture_progress().is_none() {
            return true;
        }
        self.closing = Some(window.window_handle());
        self.stop_sweep(cx);
        false
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "c" if matches!(
                self.project.setup().devices,
                crate::capture::Devices::Fake(_)
            ) && !event.is_held
                && !event.keystroke.modifiers.modified()
                && self.drag.is_none()
                && !self.tiling().dragging()
                && !TreeDrag::active_in(window, cx) =>
            {
                self.capture(cx);
            }
            "escape" if !event.is_held => {
                if TreeDrag::active_in(window, cx) && cx.stop_active_drag(window) {
                    cx.notify();
                } else if let Some(drag) = self.drag.take() {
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
            "tab" => audio_toolkit_ui::tab_focus(event.keystroke.modifiers.shift, window, cx),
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
        if self.audio.routing_pending() {
            return;
        }
        let Some(job) = AudioAccess::start(self.project.setup(), cx, || {
            self.project.start(&self.audio.hosts)
        }) else {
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
            // The project may have closed while its stream was stopping.
            cx.update(AudioAccess::release);
            let _ = this.update(cx, |this, cx| {
                // The worker can finish between frames, including a hit in the last block.
                this.update_levels(cx);
                let analysis = this.project.captured(result);
                if let Some(window) = this.closing.take() {
                    let _ = window.update(cx, |_, window, _| window.remove_window());
                    return;
                }
                if let Some(analysis) = analysis {
                    this.reveal_selection();
                    Self::run_analysis(analysis, cx);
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
        if let Some(analysis) = self.project.retry() {
            self.dismiss_menu();
            Self::run_analysis(analysis, cx);
            cx.notify();
        }
    }

    fn run_analysis(job: audio_toolkit_project::AnalysisJob, cx: &mut Context<Self>) {
        let analysis = cx.background_spawn(async move { job.run() });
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
        let size = audio_toolkit_shell::workspace_size(window, cx);
        self.details.update_workspace_size(size);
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
        let root = self.close.root(div());
        let root = if let Some(drag) = self.drag.clone() {
            drag.track(root, cx, Self::set_level, |this| this.drag = None)
        } else {
            root
        };

        let mut inspector_visible = false;
        let mut project_visible = false;
        let tiles = surface(
            self,
            viewport,
            |_, panes| {
                project_visible = panes.iter().any(|(tile, _)| tile.pane == View::Project);
                inspector_visible = panes.iter().any(|(tile, _)| tile.pane == View::Inspector);
                div()
            },
            window,
            cx,
        );
        self.bind_workspace_actions(root, cx)
            .on_action(cx.listener(Self::export_frd))
            .track_focus(&self.focus)
            .when(
                self.menu.is_none()
                    && self.dropdown.is_none()
                    && !self.title.is_editing()
                    && self.tree.editing.is_none()
                    && self.details.editing.is_none(),
                |root| {
                    self.bind_layout_actions(root, cx)
                        .key_context("Workspace")
                        .on_key_down(cx.listener(Self::key_down))
                },
            )
            .child(self.titlebar(true, window, cx))
            .child(tiles)
            .child(self.footer(
                viewport.width,
                inspector_visible,
                project_visible,
                activity,
                cx,
            ))
    }
}
