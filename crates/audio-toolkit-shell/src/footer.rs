use audio_toolkit_theme::{ui, THEME};
use gpui::{div, prelude::*, rgb, Div};

pub const FOOTER_HEIGHT: f32 = 22.;

pub fn footer_group() -> Div {
    div().flex().items_center().gap(ui(14.))
}

pub fn footer() -> Div {
    footer_group()
        .flex_none()
        .w_full()
        .h(ui(FOOTER_HEIGHT))
        .px(ui(5.))
        .bg(rgb(THEME.colors.base))
        .text_size(ui(THEME.font.caption))
        .line_height(ui(THEME.font.caption_line))
        .text_color(rgb(THEME.colors.muted))
        .whitespace_nowrap()
        .overflow_hidden()
}

pub fn footer_label(active: impl IntoElement) -> Div {
    div()
        .flex_none()
        .text_color(rgb(THEME.colors.text))
        .font_weight(THEME.font.bold)
        .child(active)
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

pub fn footer_status(id: &'static str, label: String) -> Div {
    div().min_w_0().debug_selector(move || id.into()).child(
        status(label.clone())
            .id(id)
            .role(gpui::Role::Status)
            .aria_label(label.clone())
            .min_w_0()
            .truncate()
            .debug_selector(move || label),
    )
}

pub fn footer_alert(id: &'static str, label: String, details: String) -> impl IntoElement {
    status(label.clone())
        .id(id)
        .role(gpui::Role::Alert)
        .aria_label(label)
        .aria_description(details.clone())
        .debug_selector(move || id.into())
        .tooltip(audio_toolkit_ui::tooltip(id, details))
        .min_w_0()
        .truncate()
}
