use crate::{form_body, tracked_scrollable};
use gpui::{div, prelude::*, AnyElement, App, Bounds, Div, Pixels, ScrollHandle, Window};
use std::cell::Cell;

#[derive(gpui::Action, Clone, PartialEq, Default)]
#[action(no_json, no_register)]
pub(super) struct RevealFocus(Cell<Option<Bounds<Pixels>>>);

/// Move between GPUI tab stops and ask the containing form to reveal the new one.
/// Mouse focus and wheel scrolling must leave the form where the user put it.
pub fn tab_focus(backwards: bool, window: &mut Window, cx: &mut App) {
    if backwards {
        window.focus_prev(cx);
    } else {
        window.focus_next(cx);
    }
    // A user tabbing into a text field can start typing immediately.
    window.dispatch_action(Box::new(crate::text_field::EditField), cx);
    reveal_focus(window, cx);
}

pub fn reveal_focus(window: &mut Window, cx: &mut App) {
    window.dispatch_action(Box::<RevealFocus>::default(), cx);
}

// A section can be taller than the viewport. Bubble the field's own bounds
// up to the nearest scrolling form without making the section focusable.
pub fn report_bounds(row: Div) -> Div {
    let (bounds, probe) = crate::control_bounds();
    row.child(probe)
        .on_action(move |request: &RevealFocus, _, cx| {
            request.0.set(Some(bounds.get()));
            cx.propagate();
        })
}

// Standalone actions have no field bounds. Reveal their enclosing section instead.
pub(super) fn reveal_section(
    scroll: ScrollHandle,
    fallback: Option<usize>,
) -> impl Fn(&RevealFocus, &mut Window, &mut App) {
    move |request, window, cx| {
        if let Some(bounds) = request.0.get() {
            crate::scroll::reveal(&scroll, bounds, window, cx);
        } else if let Some(index) = fallback {
            scroll.scroll_to_item(index);
            window.refresh();
        }
    }
}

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
        let scroll = window
            .use_keyed_state(self.id, cx, |_, _| ScrollHandle::new())
            .read(cx)
            .clone();
        let mut body = form_body().id(self.id);
        for (index, section) in self.sections.into_iter().enumerate() {
            let scroll = scroll.clone();
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .on_action(reveal_section(scroll, Some(index)))
                    .child(section),
            );
        }
        tracked_scrollable(body, &scroll)
    }
}
