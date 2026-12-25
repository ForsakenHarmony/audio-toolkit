//! Shared desktop window and chrome. Applications supply their own content and actions.
mod footer;
mod keycap;
#[cfg(target_os = "macos")]
mod macos;
mod scale;
mod shortcut;
mod title_bar;
pub mod title_menu;
mod window;
mod window_controls;
mod workspace;
mod workspace_bar;

pub use audio_toolkit_ui::edit::{Redo, Undo};
pub use footer::{
    footer, footer_alert, footer_divider, footer_group, footer_label, footer_status, status,
    FOOTER_HEIGHT,
};
use gpui::{prelude::*, Div};
pub use keycap::keycap;
pub use scale::workspace_size;
pub use shortcut::{shortcut, shortcut_action};
pub use title_bar::{drag_space, title_bar, TITLE_BAR_HEIGHT};
pub use window::{
    default_window_size, init_workspace, minimum_window_size, open_main_window, open_window,
    open_workspace, workspace_focus, CloseHandler,
};
pub use workspace::{controls_divider, Rename, Workspace, COMPACT_CONTROLS};
pub use workspace_bar::{ResetLayout, TitleBar, WorkspaceHost};

/// Style a full-window column while preserving any layout observers on the root.
pub fn root(container: Div) -> Div {
    styled_root(container).on_action(|_: &window::CloseWindow, window, _| window.remove_window())
}

fn styled_root(container: Div) -> Div {
    #[cfg(target_os = "macos")]
    let container = macos::bind_window(container);
    audio_toolkit_theme::root_style(container)
        .size_full()
        .flex()
        .flex_col()
        .overflow_hidden()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{div, Context, FocusHandle, TestAppContext, Window};

    struct Content(FocusHandle);

    impl Render for Content {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            root(div()).track_focus(&self.0)
        }
    }

    #[test]
    fn close_action_removes_the_window_hosting_the_shell() {
        let mut cx = TestAppContext::single();
        let window = cx.add_window(|window, cx| {
            let focus = cx.focus_handle();
            focus.focus(window, cx);
            Content(focus)
        });
        cx.run_until_parked();
        assert!(cx.read(|cx| window.read(cx).is_ok()));
        cx.dispatch_action(window.into(), window::CloseWindow);
        assert!(cx.read(|cx| window.read(cx).is_err()));
    }
}
