use audio_toolkit_theme::THEME;
use gpui::{prelude::*, px, rgb, svg, App, ClickEvent, Window};
use gpui_base::Toggle;

pub const VISIBILITY_WIDTH: f32 = 19.;

const EYE: &[u8] = include_bytes!("../assets/icons/visible.svg");
const HIDDEN: &[u8] = include_bytes!("../assets/icons/hidden.svg");

/// A separate toggle beside the tree item, so activation never selects the row.
pub fn visibility_toggle(
    id: usize,
    name: &str,
    visible: bool,
    toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Toggle {
    Toggle::new(("visibility", id))
        .accessibility_label(format!("Show {name}"))
        .pressed(visible)
        .debug_selector(move || format!("eye-{id}"))
        .flex_none()
        .w(px(VISIBILITY_WIDTH))
        .h(px(18.))
        .cursor_pointer()
        .rounded(px(THEME.radius.small))
        .hover(|s| s.bg(rgb(THEME.colors.hover)))
        .focus_visible(|s| s.bg(rgb(THEME.colors.focus())))
        .on_change(move |_, event, window, cx| toggle(event, window, cx))
        .child(
            svg()
                .data(if visible { EYE } else { HIDDEN })
                .size(px(12.))
                .text_color(rgb(if visible {
                    THEME.colors.text
                } else {
                    THEME.colors.muted
                })),
        )
}
