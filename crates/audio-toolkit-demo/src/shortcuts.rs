//! Workspace bindings are inactive while a menu, editor or drag owns the keyboard.
use crate::{chrome, AudioToolkitApp};
use gpui::{prelude::*, Action, App, Context, Div, Global, KeyBinding};
use std::{cell::Cell, rc::Rc};

gpui::actions!(
    workspace,
    [
        CaptureKey,
        PauseKey,
        DismissKey,
        FocusNext,
        FocusPrevious,
        Dismiss
    ]
);

struct Installed;
impl Global for Installed {}

pub(crate) fn install(cx: &mut App) {
    if cx.has_global::<Installed>() {
        return;
    }
    cx.set_global(Installed);
    let workspace = Some("Workspace && !TitleMenu");
    cx.bind_keys([
        KeyBinding::new("cmd-z", chrome::UndoLayout, workspace),
        KeyBinding::new("ctrl-z", chrome::UndoLayout, workspace),
        KeyBinding::new("c", CaptureKey, workspace),
        KeyBinding::new("space", PauseKey, workspace),
        KeyBinding::new("tab", FocusNext, workspace),
        KeyBinding::new("shift-tab", FocusPrevious, workspace),
        KeyBinding::new(
            "escape",
            DismissKey,
            Some("(Workspace || WorkspaceDrag) && !TitleMenu"),
        ),
    ]);
}

// GPUI resolves bindings before delivering KeyDownEvent. Only that event carries
// is_held. Dispatch once per physical press to avoid repeated captures,
// pause toggles or dismissals while a key is held.
fn on_press<K: Action>(root: Div, action: impl Action + Clone) -> Div {
    let pending = Rc::new(Cell::new(false));
    let pressed = pending.clone();
    root.on_action(move |_: &K, _, cx| {
        pending.set(true);
        cx.propagate();
    })
    .capture_key_down(move |event, window, cx| {
        if pressed.take() {
            if !event.is_held {
                window.dispatch_action(Box::new(action.clone()), cx);
            }
            cx.stop_propagation();
        }
    })
}

impl AudioToolkitApp {
    pub(crate) fn bind_shortcuts(
        &self,
        root: Div,
        window: &gpui::Window,
        cx: &mut Context<Self>,
    ) -> Div {
        if self.title.is_editing()
            || self.delay_edit.is_some()
            || self.dropdown.is_some()
            || self.menu.is_some()
        {
            return root;
        }
        let root = on_press::<DismissKey>(root, Dismiss);
        let root = root.on_action(cx.listener(|this, _: &Dismiss, _, cx| {
            if this.workspace.tiling_mut().cancel_drag()
                || this.cancel_drag(cx)
                || this.workspace.tiling_mut().restore()
            {
                cx.notify();
            } else {
                this.edit(cx, |c| c.pinned = false);
            }
        }));
        if self.workspace.tiling().dragging() || self.drag.is_some() {
            return root.key_context("WorkspaceDrag");
        }
        let root = root
            .key_context("Workspace")
            .on_action(|_: &FocusNext, window, cx| audio_toolkit_ui::tab_focus(false, window, cx))
            .on_action(|_: &FocusPrevious, window, cx| {
                audio_toolkit_ui::tab_focus(true, window, cx)
            });
        let root = on_press::<CaptureKey>(root, chrome::CaptureLive);
        // Space activates the focused control when focus leaves the workspace or tabs.
        if self.focus_handle.is_focused(window) || self.title.tabs_focus.is_focused(window) {
            on_press::<PauseKey>(root, chrome::TogglePause)
        } else {
            root
        }
    }
}
