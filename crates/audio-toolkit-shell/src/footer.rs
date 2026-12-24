use audio_toolkit_theme::{ui, THEME};
use gpui::{div, prelude::*, rgb, Div};

pub const FOOTER_HEIGHT: f32 = 22.;

pub fn footer(active: impl IntoElement) -> Div {
    div()
        .relative()
        .flex()
        .items_center()
        .flex_none()
        .w_full()
        .h(ui(FOOTER_HEIGHT))
        .px(ui(5.))
        .gap(ui(14.))
        .bg(rgb(THEME.colors.base))
        .text_size(ui(THEME.font.caption))
        .line_height(ui(THEME.font.caption_line))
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
    div().w(ui(1.)).h(ui(13.)).bg(rgb(THEME.colors.border))
}

pub fn status(label: impl IntoElement) -> Div {
    div()
        .min_w(ui(46.))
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
