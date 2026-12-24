use audio_toolkit_theme::{ui, THEME};
use audio_toolkit_ui::tooltip;
use gpui::{canvas, div, prelude::*, px, rgb, rgba, ElementId, PathBuilder};
use gpui_base::Button;

pub const CLIPPING_TOOLTIP: &str =
    "The input reached full scale. Reduce the input gain to avoid distortion.";

/// A small light with a full row-height target for acknowledgment.
pub fn clip_light(id: impl Into<ElementId>, label: &str, lit: bool) -> Button {
    Button::new(id)
        .size(ui(18.))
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
                .hover(|s| s.text_color(rgb(THEME.colors.base)))
                .focus_visible(|s| s.text_color(rgb(THEME.colors.base)))
        })
        .child(
            div()
                .size(ui(8.))
                .rounded(ui(THEME.radius.small))
                .bg(rgb(if lit {
                    THEME.meter.clip
                } else {
                    THEME.colors.base
                }))
                .when(lit, |light| light.child(clear_mark())),
        )
}

fn clear_mark() -> impl IntoElement {
    canvas(
        |_, _, _| (),
        |bounds, (), window, _| {
            let color = window.text_style().color;
            if color.a == 0. {
                return;
            }
            let zoom = audio_toolkit_theme::interface_scale(window);
            let inset = bounds.inset(px(2.) * zoom);
            let mut cross = PathBuilder::stroke(px(1.4) * zoom);
            cross.move_to(inset.origin);
            cross.line_to(inset.bottom_right());
            cross.move_to(inset.top_right());
            cross.line_to(inset.bottom_left());
            if let Ok(path) = cross.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size_full()
}
