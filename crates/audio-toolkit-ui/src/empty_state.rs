use audio_toolkit_theme::{ui, THEME};
use gpui::{div, prelude::*, rgb, svg, Div};

/// A quiet placeholder for an empty panel.
pub fn empty_state(icon: &'static [u8], message: impl IntoElement) -> Div {
    div()
        .rounded(ui(THEME.radius.panel))
        .bg(rgb(THEME.colors.panel))
        .border_1()
        .border_color(rgb(THEME.colors.border))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(ui(12.))
        .text_color(rgb(THEME.colors.muted))
        .child(
            svg()
                .data(icon)
                .w(ui(64.))
                .h(ui(32.))
                .text_color(rgb(THEME.colors.accent)),
        )
        .child(message)
}
