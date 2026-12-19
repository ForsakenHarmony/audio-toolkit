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
        .flex_1()
        .h_full()
        .window_control_area(WindowControlArea::Drag)
}
