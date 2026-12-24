//! Compact, striped Inspector tables.
use audio_toolkit_theme::{ui, THEME};
use gpui::{div, prelude::*, rgb, Div};

pub fn details_table(header: impl IntoElement) -> Div {
    div()
        .flex_none()
        .mt(ui(3.))
        .rounded(ui(THEME.radius.table))
        .bg(rgb(THEME.colors.surface))
        .overflow_hidden()
        .child(header)
}

pub fn details_header() -> Div {
    crate::row()
        .gap_0()
        .whitespace_nowrap()
        .h(ui(21.))
        .font_weight(THEME.font.bold)
        .border_b_1()
        .border_color(rgb(THEME.colors.border))
}

pub fn details_row(index: usize) -> Div {
    crate::row()
        .gap_0()
        .whitespace_nowrap()
        .h(ui(19.))
        .when(index.is_multiple_of(2), |s| s.bg(rgb(THEME.colors.raised)))
}
