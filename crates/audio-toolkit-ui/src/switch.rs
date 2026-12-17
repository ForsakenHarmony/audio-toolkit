use crate::theme::{ACTIVE, SELECTED};
use gpui::{div, prelude::*, px, rgb};
use gpui_base::Switch;

/// A labelled binary control with a visible state for both positions.
pub fn switch(id: &'static str, label: &'static str, on: bool) -> Switch {
    Switch::new(id)
        .debug_selector(move || id.into())
        .accessibility_label(label)
        .checked(on)
        .flex()
        .flex_none()
        .items_center()
        .h(px(18.))
        .focus_visible(|s| s.bg(rgb(SELECTED)).text_color(rgb(ACTIVE)))
        .cursor_pointer()
        .hover(|s| s.text_color(rgb(ACTIVE)))
        .w(px(61.))
        .gap_0()
        .child(
            div()
                .flex_1()
                .text_center()
                .child(if on { "On" } else { "Off" }),
        )
        .child(
            div()
                .flex()
                .when(on, |s| s.justify_end())
                .p(px(2.))
                .w(px(26.))
                .h(px(14.))
                .rounded(px(3.))
                .bg(rgb(if on { SELECTED } else { 0x444447 }))
                .child(div().size(px(10.)).rounded(px(2.)).bg(rgb(if on {
                    ACTIVE
                } else {
                    0xbcbcbf
                }))),
        )
}
