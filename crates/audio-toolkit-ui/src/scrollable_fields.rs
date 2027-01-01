use crate::scrollable_form::reveal_section;
use gpui::{prelude::*, App, Div, ScrollHandle, Stateful, Window};

/// Scroll a popup's fields into view as focus moves through them.
pub fn scrollable_fields(content: Stateful<Div>) -> impl IntoElement {
    ScrollableFields(content)
}

#[derive(IntoElement)]
struct ScrollableFields(Stateful<Div>);

impl RenderOnce for ScrollableFields {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scroll = window
            .use_state(cx, |_, _| ScrollHandle::new())
            .read(cx)
            .clone();
        self.0
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .on_action(reveal_section(scroll, Some(0)))
    }
}
