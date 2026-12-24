use crate::{button, menu_surface, row};
use audio_toolkit_theme::{ui, THEME};
use gpui::{div, prelude::*, px, rgb, App, ElementId, Window};
use gpui_base::{Button, Popover};

/// A compact preview with one keyboard-accessible trigger and a dismiss button.
pub fn preview_popover(
    id: impl Into<ElementId>,
    width: f32,
    disabled: bool,
    thumbnail: impl IntoElement,
    title: String,
    content: impl IntoElement + 'static,
    on_open_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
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
    if disabled {
        return trigger
            .disabled(true)
            .opacity(THEME.opacity.disabled_button)
            .cursor_default()
            .flex_none()
            .w(ui(width))
            .h(ui(14.))
            .into_any_element();
    }
    Popover::new(id)
        .flex_none()
        .w(ui(width))
        .h(ui(14.))
        .trigger(trigger)
        .on_open_change(on_open_change)
        .offset(px(4.))
        .content(move |_, _, cx| {
            let close = button("close-preview", "×")
                .accessibility_label("Close preview")
                .w(ui(18.))
                .border_0()
                .bg(rgb(THEME.colors.raised))
                .on_click(cx.listener(|state, _, window, cx| state.dismiss(window, cx)));
            menu_surface()
                .w(ui(238.))
                .p(ui(8.))
                .gap(ui(5.))
                .child(
                    row()
                        .justify_between()
                        .child(div().font_weight(THEME.font.bold).child(title))
                        .child(close),
                )
                .child(content)
        })
        .into_any_element()
}
