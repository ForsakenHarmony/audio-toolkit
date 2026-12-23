use audio_toolkit_theme::THEME;
use audio_toolkit_ui::tooltip;
use gpui::{div, prelude::*, px, rgb, ElementId};
use gpui_base::Button;

const WARNING: &str = "The input reached full scale. Reduce the input gain to avoid distortion.";

/// A small light with a full row-height target for acknowledgment.
pub fn clip_light(id: impl Into<ElementId>, label: &str, lit: bool) -> Button {
    Button::new(id)
        .size(px(18.))
        .flex_none()
        .disabled(!lit)
        .accessibility_label(if lit {
            format!("Clear {label} Clip indicator")
        } else {
            format!("{label} Clip indicator clear")
        })
        .when(lit, |button| {
            button
                .cursor_pointer()
                .aria_description(WARNING)
                .tooltip(tooltip("clip", WARNING))
                .rounded(px(THEME.radius.control))
                .hover(|s| s.bg(rgb(THEME.colors.hover)))
                .focus_visible(|s| s.border_1().border_color(rgb(THEME.colors.accent)))
        })
        .child(
            div()
                .size(px(8.))
                .rounded(px(THEME.radius.small))
                .bg(rgb(if lit {
                    THEME.meter.clip
                } else {
                    THEME.colors.base
                })),
        )
}
