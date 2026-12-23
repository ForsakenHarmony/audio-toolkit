use audio_toolkit_theme::THEME;
use gpui::{div, prelude::*, px, rgb};
use gpui_base::Button;

/// A compact action. GPUI Base manages activation, focus and disabled semantics.
pub fn button(id: &'static str, label: &'static str) -> Button {
    Button::new(id)
        .accessibility_label(label)
        .debug_selector(move || id.to_owned())
        .h(px(18.))
        .line_height(px(THEME.font.body_line))
        .rounded(px(THEME.radius.control))
        .bg(rgb(THEME.colors.button))
        .border_1()
        .border_color(rgb(THEME.colors.strong_border))
        .cursor_pointer()
        .focus_visible(|s| {
            s.border_color(rgb(THEME.colors.accent))
                .text_color(rgb(THEME.colors.accent))
        })
        .hover(|s| s.bg(rgb(THEME.colors.button_hover)))
        .active(|s| s.bg(rgb(THEME.colors.pressed)))
        .styles(|styles| {
            styles.disabled(|s| s.opacity(THEME.opacity.disabled_button).cursor_default())
        })
        .child(label)
}

/// A full-width action under a group of fields.
pub fn action_button(id: &'static str, label: &'static str) -> Button {
    button(id, label)
        .relative()
        .h(px(23.))
        .flex_none()
        .border_0()
        .bg(rgb(THEME.colors.hover))
}

/// A full-width action showing its keyboard shortcut.
pub fn shortcut_button(id: &'static str, label: &'static str, key: &'static str) -> Button {
    action_button(id, label).aria_keyshortcuts(key).child(
        div()
            .absolute()
            .right(px(6.))
            .top(px(4.))
            .px(px(4.))
            .border_1()
            .border_color(rgb(THEME.colors.outline))
            .rounded(px(THEME.radius.control))
            .text_size(px(THEME.font.small))
            .line_height(px(THEME.font.caption_line))
            .text_color(rgb(THEME.colors.label))
            .child(key),
    )
}
