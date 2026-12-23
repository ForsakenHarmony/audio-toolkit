//! Compact project tree rows. The caller supplies the columns and selection policy.
use audio_toolkit_theme::THEME;
use gpui::{
    div, prelude::*, px, rgb, App, Context, Div, ElementId, KeyDownEvent, ScrollHandle, Stateful,
    Window,
};

pub fn tree_header() -> Div {
    crate::row()
        .whitespace_nowrap()
        .px(px(6.))
        .justify_between()
        .font_weight(THEME.font.bold)
        .bg(rgb(THEME.colors.subtle))
        .border_y_1()
        .border_color(rgb(THEME.colors.base))
}

pub fn tree_row(alternate: bool, highlighted: bool) -> Div {
    crate::row()
        .gap_0()
        .whitespace_nowrap()
        .when(alternate, |s| s.bg(rgb(THEME.colors.surface)))
        .when(highlighted, |s| {
            s.bg(rgb(THEME.colors.highlight()))
                .text_color(rgb(THEME.colors.emphasis))
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .h_full()
                        .w(px(2.))
                        .bg(rgb(THEME.colors.accent)),
                )
        })
        .when(!highlighted, |s| {
            s.hover(|style| style.bg(rgb(THEME.colors.field)))
        })
}

pub fn tree_item(
    id: impl Into<ElementId>,
    name: String,
    selected: bool,
    active: bool,
) -> Stateful<Div> {
    crate::row()
        .id(id)
        .role(gpui::Role::TreeItem)
        .aria_label(name)
        .aria_selected(selected)
        .when(active, |row| row.aria_active_descendant())
        .cursor_pointer()
        .flex_1()
        .min_w_0()
        .pl(px(4.))
        .pr(px(5.))
        .gap(px(5.))
}

/// A single tab stop for a flat tree. Arrow keys move the active selection.
pub fn selection_tree<T: 'static>(
    id: &'static str,
    label: &'static str,
    height: f32,
    selected: Option<usize>,
    rows: Vec<Div>,
    select: impl Fn(&mut T, usize, &mut Context<T>) + 'static,
    cx: &mut Context<T>,
) -> impl IntoElement {
    let count = rows.len();
    let tree = div()
        .id(id)
        .role(gpui::Role::Tree)
        .aria_label(label)
        .flex_1()
        .min_h_0()
        .children(rows)
        .overflow_y_scroll()
        .when(count > 0, |tree| {
            tree.focusable()
                .tab_stop(true)
                .focus_visible(|s| s.bg(rgb(THEME.colors.selected())))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    let Some(index) = crate::Navigation::Dropdown.next_highlight(
                        &event.keystroke.key,
                        selected,
                        count,
                    ) else {
                        return;
                    };
                    select(this, index, cx);
                    cx.stop_propagation();
                    window.prevent_default();
                }))
        });
    SelectionTree {
        tree,
        selected,
        height,
    }
}

#[derive(IntoElement)]
struct SelectionTree {
    tree: Stateful<Div>,
    height: f32,
    selected: Option<usize>,
}

impl RenderOnce for SelectionTree {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Copies of the tree share selection but can have different viewport sizes.
        let state = window.use_state(cx, |_, _| {
            (ScrollHandle::new(), std::cell::Cell::new((None, 0.)))
        });
        let (scroll, previous) = state.read(cx);
        let (selection, height) = previous.replace((self.selected, self.height));
        if selection != self.selected || self.height < height {
            if let Some(index) = self.selected {
                scroll.scroll_to_item(index);
            }
        }
        self.tree.track_scroll(scroll)
    }
}

pub fn tree_value(width: f32) -> Div {
    div()
        .w(px(width))
        .flex_none()
        .border_l_1()
        .border_color(rgb(THEME.colors.base))
        .text_size(px(THEME.font.compact))
        .text_right()
}
