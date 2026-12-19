use audio_toolkit_theme::THEME;
use gpui::{div, prelude::*, px, rgb, Div};
pub const FOOTER_HEIGHT: f32 = 22.;
pub fn footer() -> Div {
    div()
        .flex()
        .items_center()
        .flex_none()
        .w_full()
        .h(px(FOOTER_HEIGHT))
        .px(px(5.))
        .gap(px(10.))
        .bg(rgb(THEME.colors.base))
        .text_size(px(THEME.font.caption))
        .line_height(px(THEME.font.caption_line))
        .text_color(rgb(THEME.colors.muted))
        .whitespace_nowrap()
        .overflow_hidden()
}
