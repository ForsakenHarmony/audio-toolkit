use audio_toolkit_theme::THEME;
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
        .focus_visible(|s| {
            s.bg(rgb(THEME.colors.selected()))
                .text_color(rgb(THEME.colors.accent))
        })
        .cursor_pointer()
        .hover(|s| s.text_color(rgb(THEME.colors.accent)))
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
                .rounded(px(THEME.radius.control))
                .bg(rgb(if on {
                    THEME.colors.selected()
                } else {
                    THEME.colors.strong_border
                }))
                .child(
                    div()
                        .size(px(10.))
                        .rounded(px(THEME.radius.small))
                        .bg(rgb(if on {
                            THEME.colors.accent
                        } else {
                            THEME.colors.value
                        })),
                ),
        )
}
