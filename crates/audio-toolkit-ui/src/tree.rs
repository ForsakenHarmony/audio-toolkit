//! Compact project tree rows. The caller supplies the columns and selection policy.
use audio_toolkit_theme::THEME;
use gpui::{
    div, prelude::*, px, rgb, App, Context, Div, ElementId, KeyDownEvent, ScrollHandle, Stateful,
    Window,
};

pub fn tree_header() -> Div {
    crate::row()
        .whitespace_nowrap()
        .pl(px(6.))
        .pr(px(crate::VISIBILITY_WIDTH + 8.))
        .justify_between()
        .font_weight(THEME.font.bold)
        .bg(rgb(THEME.colors.subtle))
        .border_y_1()
        .border_color(rgb(THEME.colors.base))
}

pub fn tree_row(alternate: bool, highlighted: bool) -> Div {
    crate::row()
        .group("tree-row")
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

/// Apply to the parts of a hidden row that can dim without obscuring warnings.
pub fn dim_tree_content<T: InteractiveElement + Styled>(content: T) -> T {
    content
        .opacity(THEME.opacity.hidden_trace)
        .group_hover("tree-row", |s| s.opacity(1.))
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

pub fn tree_folder(
    id: impl Into<ElementId>,
    name: impl Into<gpui::SharedString>,
    expanded: bool,
) -> Stateful<Div> {
    let name = name.into();
    crate::row()
        .id(id)
        .role(gpui::Role::TreeItem)
        .aria_label(name.clone())
        .aria_expanded(expanded)
        .cursor_pointer()
        .hover(|s| s.bg(rgb(THEME.colors.hover)))
        .px(px(4.))
        .gap(px(5.))
        .child(
            div()
                .w(px(9.))
                .text_center()
                .text_color(rgb(THEME.colors.label))
                .text_size(px(THEME.font.small))
                .child(if expanded { "▾" } else { "▸" }),
        )
        .child(div().min_w_0().truncate().child(name))
}

pub fn tree_branch(content: Div) -> Div {
    content
        .ml(px(7.))
        .border_l_1()
        .border_color(rgb(THEME.colors.border))
        .pl(px(1.))
}

/// The selection pairs the row index with whether its detail row is visible.
/// When details appear, scroll them into view along with the selected item.
/// A collapsed group has no rows.
pub fn selection_tree<T: 'static>(
    label: &'static str,
    height: f32,
    selection: Option<(usize, bool)>,
    rows: Option<Vec<Div>>,
    select: impl Fn(&mut T, usize, &mut Context<T>) + 'static,
    toggle: impl Fn(&mut T, &mut Context<T>) + Copy + 'static,
    cx: &mut Context<T>,
) -> impl IntoElement {
    let expanded = rows.is_some();
    let selected = selection.map(|(i, _)| i);
    let rows = rows.unwrap_or_default();
    let folder = tree_folder("folder", label, expanded)
        .when(!expanded, |folder| folder.aria_active_descendant())
        .debug_selector(move || label.into())
        .on_click(cx.listener(move |this, _, _, cx| toggle(this, cx)));
    let tree = div()
        .id(label)
        .role(gpui::Role::Tree)
        .aria_label(label)
        .flex_1()
        .min_h_0()
        .child(folder)
        .pr(px(3.))
        .focusable()
        .tab_stop(true)
        .focus_visible(|s| s.bg(rgb(THEME.colors.selected())))
        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
            let key = event.keystroke.key.as_str();
            if (expanded && key == "left") || (!expanded && matches!(key, "right" | "enter")) {
                toggle(this, cx);
                cx.stop_propagation();
                window.prevent_default();
            }
        }));
    SelectionTree {
        tree,
        rows,
        select: Box::new(cx.listener(move |this, index: &usize, _, cx| select(this, *index, cx))),
        // The folder is the first scroll child.
        selected: if expanded {
            selected.map(|i| i + 1)
        } else {
            Some(0)
        },
        height,
        has_detail: expanded && selection.is_some_and(|(_, detail)| detail),
    }
}

type SelectRow = Box<dyn Fn(&usize, &mut Window, &mut App)>;

#[derive(IntoElement)]
struct SelectionTree {
    tree: Stateful<Div>,
    rows: Vec<Div>,
    select: SelectRow,
    height: f32,
    selected: Option<usize>,
    has_detail: bool,
}

impl RenderOnce for SelectionTree {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Copies of the tree share selection but can have different viewport sizes.
        let mut focused = None;
        let mut handles = Vec::with_capacity(self.rows.len());
        let tree = self
            .tree
            .children(self.rows.into_iter().enumerate().map(|(i, row)| {
                let focus = window.use_keyed_state(("tree-row", i), cx, |_, cx| cx.focus_handle());
                let handle = focus.read(cx);
                if handle.contains_focused(window, cx) {
                    focused = Some(i + 1);
                }
                handles.push(handle.clone());
                tree_branch(row).track_focus(handle)
            }))
            .on_key_down(move |event, window, cx| {
                let current = self.selected.and_then(|i| i.checked_sub(1));
                if let Some(index) = crate::Navigation::Dropdown.next_highlight(
                    &event.keystroke.key,
                    current,
                    handles.len(),
                ) {
                    window.focus(&handles[index], cx);
                    (self.select)(&index, window, cx);
                    cx.stop_propagation();
                    window.prevent_default();
                }
            });
        let state = window.use_state(cx, |_, _| {
            (
                ScrollHandle::new(),
                std::cell::Cell::new((None, 0., false, None)),
            )
        });
        let (scroll, previous) = state.read(cx);
        let (selection, height, detail, last_focus) =
            previous.replace((self.selected, self.height, self.has_detail, focused));
        // Tab can reach a control on a different row without changing selection.
        if let Some(index) = focused.filter(|_| focused != last_focus || self.height < height) {
            scroll.scroll_to_item(index);
        } else if selection != self.selected || self.height < height || (self.has_detail && !detail)
        {
            if let Some(index) = self.selected {
                scroll.scroll_to_item(index);
            }
        }
        crate::tracked_scrollable(tree, scroll)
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

pub fn tree_actions() -> Div {
    crate::row()
        .h(px(21.))
        .bg(rgb(THEME.colors.surface))
        .border_y_1()
        .border_color(rgb(THEME.colors.base))
        .px(px(5.))
        .gap(px(4.))
        .whitespace_nowrap()
}

pub fn tree_action(id: &'static str, label: &'static str) -> gpui_base::Button {
    crate::button(id, label)
        .px(px(5.))
        .border_0()
        .bg(rgb(THEME.colors.surface))
        .focus_visible(|s| {
            s.bg(rgb(THEME.colors.focus()))
                .text_color(rgb(THEME.colors.emphasis))
        })
}
