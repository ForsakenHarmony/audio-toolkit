use crate::window_controls;
use audio_toolkit_theme::{ui, THEME};
use gpui::{div, prelude::*, px, rgb, svg, Div, Window, WindowControlArea};
pub const TITLE_BAR_HEIGHT: f32 = 32.;

/// The content builder receives the leading inset so it can align popups with the title.
pub fn title_bar(
    window: &Window,
    reserve_controls: bool,
    content: impl FnOnce(Div, f32) -> Div,
) -> Div {
    let left = if cfg!(target_os = "macos") && reserve_controls && !window.is_fullscreen() {
        78. / audio_toolkit_theme::interface_scale(window)
    } else {
        8.
    };
    let row = div()
        .relative()
        .flex()
        .items_center()
        .flex_none()
        .w_full()
        .h(ui(TITLE_BAR_HEIGHT))
        .pl(ui(left))
        .pr(ui(5.))
        .gap(ui(4.))
        .text_size(ui(THEME.font.title))
        .line_height(ui(THEME.font.title_line))
        .text_color(rgb(THEME.colors.text))
        .whitespace_nowrap()
        .bg(rgb(THEME.colors.base));
    content(row, left).when(reserve_controls && cfg!(target_os = "windows"), |row| {
        row.child(window_controls::WindowsWindowControls::new(
            px(TITLE_BAR_HEIGHT) * audio_toolkit_theme::interface_scale(window),
        ))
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
        .w(ui(1.))
        .h(ui(16.))
        .ml(ui(3.))
        .mr(ui(6.))
        .bg(rgb(THEME.colors.border))
}

pub(super) fn layout_label(name: &str, active: bool) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(ui(21.))
        .max_w(ui(155.))
        // GPUI rounds each tab's text width up before adding padding.
        .pl(ui(10.75))
        .pr(ui(11.))
        .pt(ui(1.))
        .rounded(ui(THEME.radius.control))
        .when(active, |tab| {
            tab.bg(rgb(THEME.colors.selected()))
                .text_color(rgb(THEME.colors.selected_text()))
        })
        .child(div().min_w_0().truncate().child(name.to_owned()))
}

pub(super) fn settings_icon() -> impl IntoElement {
    svg()
        .data(include_bytes!("../assets/settings.svg"))
        .size(ui(15.))
        .text_color(rgb(THEME.colors.value))
}
