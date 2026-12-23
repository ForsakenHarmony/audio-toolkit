use crate::window_controls;
use audio_toolkit_theme::THEME;
use gpui::{div, prelude::*, px, rgb, svg, Div, Window, WindowControlArea};
pub const TITLE_BAR_HEIGHT: f32 = 32.;

/// The content builder receives the leading inset so it can align popups with the title.
pub fn title_bar(
    window: &Window,
    reserve_controls: bool,
    content: impl FnOnce(Div, f32) -> Div,
) -> Div {
    let left = if cfg!(target_os = "macos") && reserve_controls && !window.is_fullscreen() {
        78.
    } else {
        8.
    };
    let row = div()
        .relative()
        .flex()
        .items_center()
        .flex_none()
        .w_full()
        .h(px(TITLE_BAR_HEIGHT))
        .pl(px(left))
        .pr(px(5.))
        .gap(px(4.))
        .text_size(px(THEME.font.title))
        .line_height(px(THEME.font.title_line))
        .text_color(rgb(THEME.colors.text))
        .whitespace_nowrap()
        .bg(rgb(THEME.colors.base))
        .child(
            svg()
                .data(include_bytes!("../assets/volt.svg"))
                .w(px(67.))
                .h(px(19.))
                .mr(px(2.))
                .text_color(rgb(THEME.colors.accent)),
        );
    content(row, left).when(reserve_controls && cfg!(target_os = "windows"), |row| {
        row.child(window_controls::WindowsWindowControls::new(px(
            TITLE_BAR_HEIGHT,
        )))
    })
}

pub fn drag_space() -> Div {
    div()
        .debug_selector(|| "title-drag-space".into())
        .flex_1()
        .h_full()
        .window_control_area(WindowControlArea::Drag)
}

pub(super) fn title_divider() -> Div {
    div()
        .w(px(1.))
        .h(px(16.))
        .ml(px(3.))
        .mr(px(6.))
        .bg(rgb(THEME.colors.border))
}

pub(super) fn layout_label(name: &str, active: bool) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(px(21.))
        .max_w(px(155.))
        // GPUI rounds each tab's text width up before adding padding.
        .pl(px(10.75))
        .pr(px(11.))
        .pt(px(1.))
        .rounded(px(THEME.radius.control))
        .when(active, |tab| {
            tab.bg(rgb(THEME.colors.selected()))
                .text_color(rgb(THEME.colors.selected_text()))
        })
        .child(div().min_w_0().truncate().child(name.to_owned()))
}

pub(super) fn settings_icon() -> impl IntoElement {
    svg()
        .data(include_bytes!("../assets/settings.svg"))
        .size(px(15.))
        .text_color(rgb(THEME.colors.value))
}
