mod audio_setup;
mod footer;
mod header;
mod pane;
mod panel;
mod title_bar;
mod traces;

#[cfg(all(test, debug_assertions))]
mod tests;

use crate::capture::{analyze, Project};
use audio_toolkit_shell::{self as shell, TitleBar, Workspace, WorkspaceHost};
use audio_toolkit_tiling::{surface, Host, OpenMenu, TileId, Viewport};
use audio_toolkit_ui::{Linear, OpenDropdown, SliderDrag};
use gpui::{div, prelude::*, Context, FocusHandle, KeyBinding, KeyDownEvent, Window};
use pane::View;

pub(crate) struct MeasurementWorkspace {
    focus: FocusHandle,
    workspace: Workspace<View>,
    title: TitleBar,
    menu: Option<OpenMenu>,
    show_shortcuts: bool,
    project: Project,
    audio: audio_setup::Discovery,
    dropdown: Option<(TileId, OpenDropdown)>,
    drag: Option<SliderDrag<Linear>>,
    cursor_hz: f32,
    pinned: bool,
}

impl MeasurementWorkspace {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        audio_toolkit_theme::load_fonts(cx);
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

        Self {
            focus,
            workspace,
            title: TitleBar::new(window, cx),
            menu: None,
            show_shortcuts: true,
            project: Project::default(),
            audio: audio_setup::Discovery::default(),
            dropdown: None,
            drag: None,
            cursor_hz: 1600.,
            pinned: true,
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "c" if !event.is_held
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
        let Some(job) = self.project.start() else {
            return;
        };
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
            let Ok(Some(recording)) = this.update(cx, |this, cx| {
                let recording = this.project.captured(result);
                cx.notify();
                recording
            }) else {
                return;
            };

            let result = cx
                .background_spawn(async move { analyze(&recording) })
                .await;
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

        if self.project.can_stop() {
            window.request_animation_frame();
        }
        let root = shell::root(div());
        let root = if let Some(drag) = self.drag {
            drag.track(root, cx, Self::set_level, |this| this.drag = None)
        } else {
            root
        };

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
            .child(
                surface(self, viewport, |_| div(), window, cx)
                    .when_some(self.menu.as_ref(), |s, menu| s.child(menu.view.clone())),
            )
            .child(self.footer(cx))
    }
}
