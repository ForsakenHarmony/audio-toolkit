use audio_toolkit_theme::{ui, THEME};
use gpui::{div, prelude::*, rgb};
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
        .h(ui(crate::CONTROL_HEIGHT))
        .focus_visible(|s| {
            s.bg(rgb(THEME.colors.selected()))
                .text_color(rgb(THEME.colors.accent))
        })
        .cursor_pointer()
        .hover(|s| s.text_color(rgb(THEME.colors.accent)))
        .w(ui(61.))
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
                .p(ui(2.))
                .w(ui(26.))
                .h(ui(14.))
                .rounded(ui(THEME.radius.control))
                .bg(rgb(if on {
                    THEME.colors.selected()
                } else {
                    THEME.colors.strong_border
                }))
                .child(
                    div()
                        .size(ui(10.))
                        .rounded(ui(THEME.radius.small))
                        .bg(rgb(if on {
                            THEME.colors.accent
                        } else {
                            THEME.colors.value
                        })),
                ),
        )
}
