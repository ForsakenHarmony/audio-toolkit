use audio_toolkit_theme::{ui, THEME};
use gpui::{div, prelude::*, rgb, Div};

pub fn keycap(key: &'static str) -> Div {
    div()
        .text_size(ui(THEME.font.small))
        .line_height(ui(THEME.font.small_line))
        .text_color(rgb(THEME.colors.text))
        .border_1()
        .border_color(rgb(THEME.colors.outline))
        .rounded(ui(THEME.radius.control))
        .px(ui(3.))
        .child(key)
}
