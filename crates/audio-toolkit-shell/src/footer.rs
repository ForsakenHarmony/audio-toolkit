use audio_toolkit_theme::THEME;
use gpui::{div, prelude::*, px, rgb, Div};

pub const FOOTER_HEIGHT: f32 = 22.;

pub fn footer(active: impl IntoElement) -> Div {
    div()
        .relative()
        .flex()
        .items_center()
        .flex_none()
        .w_full()
        .h(px(FOOTER_HEIGHT))
        .px(px(5.))
        .gap(px(14.))
        .bg(rgb(THEME.colors.base))
        .text_size(px(THEME.font.caption))
        .line_height(px(THEME.font.caption_line))
        .text_color(rgb(THEME.colors.muted))
        .whitespace_nowrap()
        .overflow_hidden()
        .child(
            div()
                .flex_none()
                .text_color(rgb(THEME.colors.text))
                .font_weight(THEME.font.bold)
                .child(active),
        )
}

pub fn footer_divider() -> Div {
    div().w(px(1.)).h(px(13.)).bg(rgb(THEME.colors.border))
}

pub fn status(label: impl IntoElement) -> Div {
    div()
        .min_w(px(46.))
        .text_color(rgb(THEME.colors.text))
        .child(label)
}

/// Center the status on the window, independent of the width of either side.
pub fn centered_status(id: &'static str, label: String) -> Div {
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div().debug_selector(move || id.into()).child(
                status(label.clone())
                    .id(id)
                    .role(gpui::Role::Status)
                    .debug_selector(move || label),
            ),
        )
}
