use audio_toolkit_theme::{ui, THEME};
use gpui::{div, prelude::*, rgb, svg, Div, Stateful};

/// A shortcut hint that can also be activated by pointer or keyboard.
pub fn shortcut_action(id: &'static str, key: &'static str, label: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(label)
        .rounded(ui(THEME.radius.control))
        .focusable()
        .tab_stop(true)
        .focus_visible(|s| s.bg(rgb(THEME.colors.selected())))
        .cursor_pointer()
        .debug_selector(move || id.into())
        .aria_keyshortcuts(key)
        .hover(|s| s.text_color(rgb(THEME.colors.text)))
        .child(shortcut(key, label))
}

pub fn shortcut(key: &'static str, label: &'static str) -> impl IntoElement {
    div()
        .id(format!("shortcut-{key}"))
        .debug_selector(move || format!("shortcut-{key}"))
        .role(gpui::Role::Label)
        .aria_label(format!("{key} {label}"))
        .flex()
        .flex_none()
        .items_center()
        .gap(ui(5.))
        .child(input(key))
        .child(label)
}

fn input(key: &'static str) -> Div {
    let symbols = div()
        .flex()
        .items_center()
        .gap(ui(3.))
        .text_color(rgb(THEME.colors.text))
        .font_weight(THEME.font.bold);
    match key {
        "Drag" => symbols.child(mouse(true)),
        "Alt-drag" => symbols
            .child(modifier("Alt", include_bytes!("../assets/option.svg")))
            .child(mouse(true)),
        "Click" => symbols.child(mouse(false)),
        "Shift-click" => symbols
            .child(modifier("Shift", include_bytes!("../assets/shift.svg")))
            .child(mouse(false)),
        "Space" => symbols.child(icon(include_bytes!("../assets/space.svg"), 12.)),
        "Escape" | "Esc" => symbols.child("Esc"),
        letter if letter.len() == 1 => symbols.text_size(ui(13.)).child(letter),
        text => symbols.child(text),
    }
}

fn modifier(name: &'static str, symbol: &'static [u8]) -> impl IntoElement {
    if cfg!(target_os = "macos") {
        icon(symbol, 12.).into_any_element()
    } else {
        name.into_any_element()
    }
}

fn mouse(drag: bool) -> Div {
    div()
        .flex()
        .items_center()
        .child(icon(include_bytes!("../assets/mouse.svg"), 9.))
        .when(drag, |row| {
            row.child(icon(include_bytes!("../assets/drag-arrow.svg"), 8.25))
        })
}

fn icon(data: &'static [u8], width: f32) -> impl IntoElement {
    svg()
        .data(data)
        .text_color(rgb(THEME.colors.text))
        .w(ui(width))
        .h(ui(12.))
        .flex_none()
}
