use audio_toolkit_theme::{ui, THEME};
use gpui::{canvas, prelude::*, px, rgb, svg, App, ClickEvent, ScrollHandle, Window};
use gpui_base::Toggle;
use std::cell::Cell;

pub const VISIBILITY_WIDTH: f32 = 19.;

const EYE: &[u8] = include_bytes!("../assets/icons/visible.svg");
const HIDDEN: &[u8] = include_bytes!("../assets/icons/hidden.svg");

/// A separate toggle beside the tree item, so activation never selects the row.
pub fn visibility_toggle(
    id: usize,
    name: &str,
    visible: bool,
    toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> VisibilityToggle {
    let button = Toggle::new(("visibility", id))
        .accessibility_label(format!("Show {name}"))
        .pressed(visible)
        .debug_selector(move || format!("eye-{id}"))
        .flex_none()
        .w(ui(VISIBILITY_WIDTH))
        .h(ui(18.))
        .cursor_pointer()
        .rounded(ui(THEME.radius.small))
        .hover(|s| s.bg(rgb(THEME.colors.hover)))
        .focus_visible(|s| s.bg(rgb(THEME.colors.focus())))
        .on_change(move |_, event, window, cx| toggle(event, window, cx))
        .child(
            svg()
                .data(if visible { EYE } else { HIDDEN })
                .size(ui(12.))
                .text_color(rgb(if visible {
                    THEME.colors.text
                } else {
                    THEME.colors.muted
                })),
        );
    VisibilityToggle {
        id,
        button,
        scroll: None,
    }
}

#[derive(IntoElement)]
pub struct VisibilityToggle {
    id: usize,
    button: Toggle,
    scroll: Option<ScrollHandle>,
}

impl VisibilityToggle {
    /// Nested trees cannot use ScrollHandle::scroll_to_item on individual leaves.
    pub fn reveal_in(mut self, scroll: &ScrollHandle) -> Self {
        self.scroll = Some(scroll.clone());
        self
    }
}

impl RenderOnce for VisibilityToggle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Some(scroll) = self.scroll else {
            return self.button;
        };
        let state = window.use_keyed_state(("eye-focus", self.id), cx, |_, cx| {
            (cx.focus_handle(), Cell::new(false))
        });
        let (handle, was_focused) = state.read(cx);
        let focused = handle.is_focused(window);
        let previously_focused = was_focused.replace(focused);
        let button = self.button.track_focus(handle);
        if !focused || previously_focused || !window.last_input_was_keyboard() {
            return button;
        }

        button.child(
            canvas(
                move |bounds, window, cx| {
                    let viewport = scroll.bounds();
                    let delta = (viewport.top() - bounds.top()).max(px(0.))
                        + (viewport.bottom() - bounds.bottom()).min(px(0.));
                    if delta != px(0.) {
                        let mut offset = scroll.offset();
                        offset.y += delta;
                        scroll.set_offset(offset);
                        window.defer(cx, |window, _| window.refresh());
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0(),
        )
    }
}
