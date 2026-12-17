use crate::theme::ACTIVE;
use gpui::{prelude::*, px, rgb};
use gpui_base::Button;

/// A compact action. GPUI Base manages activation, focus and disabled semantics.
pub fn button(id: &'static str, label: &'static str) -> Button {
    Button::new(id)
        .accessibility_label(label)
        .debug_selector(move || id.to_owned())
        .h(px(18.))
        .line_height(px(14.))
        .rounded(px(3.))
        .bg(rgb(0x39393b))
        .border_1()
        .border_color(rgb(0x424244))
        .cursor_pointer()
        .focus_visible(|s| s.border_color(rgb(ACTIVE)).text_color(rgb(ACTIVE)))
        .hover(|s| s.bg(rgb(0x49494c)))
        .active(|s| s.bg(rgb(0x505054)))
        .styles(|styles| styles.disabled(|s| s.opacity(0.45).cursor_default()))
        .child(label)
}
