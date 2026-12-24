use crate::{form_body, tracked_scrollable};
use gpui::{div, prelude::*, AnyElement, App, ScrollHandle, Window};
use std::cell::Cell;

/// A scrolling form reveals each group as keyboard focus enters it.
pub fn scrollable_form(id: &'static str) -> ScrollableForm {
    ScrollableForm {
        id,
        sections: Vec::new(),
    }
}

#[derive(IntoElement)]
pub struct ScrollableForm {
    id: &'static str,
    sections: Vec<AnyElement>,
}

impl ParentElement for ScrollableForm {
    fn extend(&mut self, children: impl IntoIterator<Item = AnyElement>) {
        self.sections.extend(children);
    }
}

impl RenderOnce for ScrollableForm {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state =
            window.use_keyed_state(self.id, cx, |_, _| (ScrollHandle::new(), Cell::new(None)));
        let mut current = None;
        let mut body = form_body().id(self.id);
        for (index, section) in self.sections.into_iter().enumerate() {
            let group =
                window.use_keyed_state(("form-group", index), cx, |_, cx| cx.focus_handle());
            let focus = group.read(cx);
            if focus.contains_focused(window, cx) {
                current = Some(index);
            }
            body = body.child(
                div()
                    .id(("section", index))
                    .flex()
                    .flex_col()
                    .flex_none()
                    .track_focus(focus)
                    .child(section),
            );
        }
        // Scroll once on entry so the mouse wheel can still move a focused group away.
        let (scroll, previous) = state.read(cx);
        if previous.replace(current) != current && window.last_input_was_keyboard() {
            if let Some(index) = current {
                scroll.scroll_to_item(index);
            }
        }
        tracked_scrollable(body, scroll)
    }
}
