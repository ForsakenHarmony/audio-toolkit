mod footer;
mod pane;
mod title_bar;

#[cfg(all(test, debug_assertions))]
mod tests;

use audio_toolkit_shell::{self as shell, TitleBar, Workspace, WorkspaceHost};
use audio_toolkit_tiling::{surface, Host, Layout, OpenMenu, Preset, TileId, Viewport};
use gpui::{div, prelude::*, Context, FocusHandle, KeyBinding, KeyDownEvent, Window};
use pane::Measurements;

pub(crate) struct MeasurementWorkspace {
    focus: FocusHandle,
    workspace: Workspace<Measurements>,
    title: TitleBar,
    menu: Option<OpenMenu>,
    show_shortcuts: bool,
}

impl MeasurementWorkspace {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        audio_toolkit_theme::load_fonts(cx);
        let id = TileId(0);
        let layout = Layout::new(Preset::leaf(id, Measurements), id);
        let workspace = Workspace::new(None, [("Measurement", layout)]);
        window.set_window_title(&workspace.title());
        let focus = cx.focus_handle();
        focus.focus(window, cx);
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
            let dragging = this.tiling_mut().cancel_drag();
            if this.menu.take().is_some() || dragging {
                window.focus(&this.focus, cx);
                cx.notify();
            }
        })
        .detach();

        Self {
            focus,
            workspace,
            title: TitleBar::new(cx.focus_handle()),
            menu: None,
            show_shortcuts: true,
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "escape" if !event.is_held => {
                if self.tiling_mut().cancel_drag() || self.tiling_mut().restore() {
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

        self.bind_workspace_actions(shell::root(div()), cx)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &title_bar::ToggleShortcuts, _, cx| {
                this.show_shortcuts = !this.show_shortcuts;
                cx.notify();
            }))
            .when(self.menu.is_none() && !self.title.is_editing(), |root| {
                root.key_context("Measurement")
                    .on_key_down(cx.listener(Self::key_down))
            })
            .child(self.titlebar(true, window, cx))
            .child(
                surface(self, viewport, |_| div(), window, cx)
                    .when_some(self.menu.as_ref(), |s, menu| s.child(menu.view.clone())),
            )
            .child(self.footer())
    }
}
