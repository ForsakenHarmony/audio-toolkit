//! Shared desktop window and chrome. Applications supply their own content and actions.
mod footer;
mod title_bar;
mod window;
mod window_controls;

pub use footer::{footer, FOOTER_HEIGHT};
use gpui::{prelude::*, Div};
pub use title_bar::{drag_space, title_bar, TITLE_BAR_HEIGHT};
pub use window::open_main_window;

/// Style a full-window column while preserving any layout observers on the root.
pub fn root(container: Div) -> Div {
    audio_toolkit_theme::root_style(container)
        .on_action(|_: &window::CloseWindow, window, _| window.remove_window())
        .size_full()
        .flex()
        .flex_col()
        .overflow_hidden()
}
