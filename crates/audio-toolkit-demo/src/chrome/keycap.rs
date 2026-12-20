use audio_toolkit_theme::THEME;
use gpui::{div, prelude::*, px, rgb, Div};

pub(super) fn keycap(key: &'static str) -> Div {
    div()
        .text_size(px(THEME.font.small))
        .line_height(px(THEME.font.small_line))
        .text_color(rgb(THEME.colors.text))
        .border_1()
        .border_color(rgb(THEME.colors.outline))
        .rounded(px(THEME.radius.control))
        .px(px(3.))
        .child(key)
}
