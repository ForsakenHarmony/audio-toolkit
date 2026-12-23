use audio_toolkit_theme::THEME;
use audio_toolkit_ui::tooltip;
use gpui::{div, prelude::*, px, rgb, rgba, ElementId};
use gpui_base::Button;

pub const CLIPPING_TOOLTIP: &str =
    "The input reached full scale. Reduce the input gain to avoid distortion.";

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
                .capture_key_down(|event, window, cx| {
                    // A key held from an earlier sweep must not arm this light.
                    if event.is_held
                        && !event.keystroke.modifiers.modified()
                        && matches!(event.keystroke.key.as_str(), "enter" | "space")
                    {
                        window.prevent_default();
                        cx.stop_propagation();
                    }
                })
                .aria_description(CLIPPING_TOOLTIP)
                .tooltip(tooltip("clip", CLIPPING_TOOLTIP))
                .text_color(rgba(0))
                .text_size(px(THEME.font.small))
                .font_weight(THEME.font.bold)
                .hover(|s| s.text_color(rgb(THEME.colors.base)))
                .focus_visible(|s| s.text_color(rgb(THEME.colors.base)))
        })
        .child(
            div()
                .absolute()
                .size(px(8.))
                .rounded(px(THEME.radius.small))
                .bg(rgb(if lit {
                    THEME.meter.clip
                } else {
                    THEME.colors.base
                })),
        )
        .when(lit, |button| {
            button.child(div().relative().bottom(px(1.)).child("×"))
        })
}
