use crate::theme::THEME;
use gpui::{prelude::*, px, rgb};
use gpui_base::Button;

/// A compact action. GPUI Base manages activation, focus and disabled semantics.
pub fn button(id: &'static str, label: &'static str) -> Button {
    Button::new(id)
        .accessibility_label(label)
        .debug_selector(move || id.to_owned())
        .h(px(18.))
        .line_height(px(THEME.font.body_line))
        .rounded(px(THEME.radius.control))
        .bg(rgb(THEME.controls.button))
        .border_1()
        .border_color(rgb(THEME.controls.button_border))
        .cursor_pointer()
        .focus_visible(|s| {
            s.border_color(rgb(THEME.colors.accent))
                .text_color(rgb(THEME.colors.accent))
        })
        .hover(|s| s.bg(rgb(THEME.controls.button_hover)))
        .active(|s| s.bg(rgb(THEME.controls.button_pressed)))
        .styles(|styles| {
            styles.disabled(|s| s.opacity(THEME.opacity.disabled_button).cursor_default())
        })
        .child(label)
}
