use audio_toolkit_theme::THEME;
use audio_toolkit_ui::tooltip;
use gpui::{div, prelude::*, px, rgb, rgba, ElementId, StyleRefinement};
use gpui_base::Button;

const WARNING: &str = "The input reached full scale. Reduce the input gain to avoid distortion.";

fn clear_action(style: StyleRefinement) -> StyleRefinement {
    style
        .bg(rgb(THEME.meter.clip))
        .border_2()
        .border_color(rgb(THEME.colors.base))
        .text_color(rgb(THEME.colors.base))
}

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
                .aria_description(WARNING)
                .tooltip(tooltip("clip", WARNING))
                .rounded(px(THEME.radius.group))
                .text_color(rgba(0))
                .text_size(px(13.))
                .font_weight(THEME.font.bold)
                .hover(clear_action)
                .focus_visible(clear_action)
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
        .when(lit, |button| button.child("×"))
}
