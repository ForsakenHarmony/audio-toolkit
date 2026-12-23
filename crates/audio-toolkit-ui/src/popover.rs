use crate::{button, menu_surface, row};
use audio_toolkit_theme::THEME;
use gpui::{div, prelude::*, px, rgb, ElementId};
use gpui_base::{Button, Popover};

/// A compact preview with one keyboard-accessible trigger and a dismiss button.
pub fn preview_popover(
    id: impl Into<ElementId>,
    width: f32,
    thumbnail: impl IntoElement,
    title: String,
    content: impl IntoElement + 'static,
) -> impl IntoElement {
    let trigger = Button::new("preview-trigger")
        .debug_selector(|| "preview-trigger".into())
        .accessibility_label(format!("Preview {title}"))
        .size_full()
        .cursor_pointer()
        .bg(rgb(THEME.colors.base))
        .border_1()
        .border_color(rgb(THEME.colors.border))
        .hover(|s| s.border_color(rgb(THEME.colors.accent)))
        .focus_visible(|s| s.border_color(rgb(THEME.colors.accent)))
        .child(thumbnail);
    Popover::new(id)
        .flex_none()
        .w(px(width))
        .h(px(14.))
        .trigger(trigger)
        .offset(px(4.))
        .content(move |_, _, cx| {
            let close = button("close-preview", "×")
                .accessibility_label("Close preview")
                .w(px(18.))
                .border_0()
                .bg(rgb(THEME.colors.raised))
                .on_click(cx.listener(|state, _, window, cx| state.dismiss(window, cx)));
            menu_surface()
                .w(px(238.))
                .p(px(8.))
                .gap(px(5.))
                .child(
                    row()
                        .justify_between()
                        .child(div().font_weight(THEME.font.bold).child(title))
                        .child(close),
                )
                .child(content)
        })
}
