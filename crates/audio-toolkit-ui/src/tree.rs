//! Compact project tree rows. The caller supplies the columns and selection policy.
use audio_toolkit_theme::{ui, THEME};
use gpui::{
    div, prelude::*, rgb, App, Div, ElementId, KeyDownEvent, ScrollHandle, Stateful, Window,
};

pub const TREE_GUTTER: f32 = 3.;
pub const TREE_VALUE_GAP: f32 = 5.;

/// Reserve the same trailing space as the rows, including the scrollbar
/// gutter, the visibility control and the gap beside the value.
pub fn tree_header(gutter: f32, value_gap: f32) -> Div {
    crate::row()
        .whitespace_nowrap()
        .pl(ui(6.))
        .pr(ui(gutter + crate::VISIBILITY_WIDTH + value_gap))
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
                        .w(ui(2.))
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
    value_gap: f32,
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
        .pl(ui(4.))
        .pr(ui(value_gap))
        .gap(ui(5.))
}

pub fn tree_folder(
    id: impl Into<ElementId>,
    name: impl Into<gpui::SharedString>,
    expanded: bool,
    active: bool,
) -> Stateful<Div> {
    let name = name.into();
    crate::row()
        .id(id)
        .role(gpui::Role::TreeItem)
        .aria_label(name.clone())
        .aria_expanded(expanded)
        .when(active, |s| {
            s.aria_active_descendant().bg(rgb(THEME.colors.selected()))
        })
        .cursor_pointer()
        .hover(|s| s.bg(rgb(THEME.colors.hover)))
        .px(ui(4.))
        .gap(ui(5.))
        .child(
            div()
                .w(ui(9.))
                .text_center()
                .text_color(rgb(THEME.colors.label))
                .text_size(ui(THEME.font.small))
                .child(if expanded { "▾" } else { "▸" }),
        )
        .child(div().min_w_0().truncate().child(name))
}

pub fn tree_branch(content: Div) -> Div {
    content
        .ml(ui(7.))
        .border_l_1()
        .border_color(rgb(THEME.colors.border))
        .pl(ui(1.))
}

/// Rows are already flattened in display order. Their stable keys retain focus
/// when items move. The caller owns navigation between branches and leaves.
pub fn selection_tree(
    label: &'static str,
    height: f32,
    selection: Option<(usize, bool)>,
    rows: Vec<(ElementId, Div)>,
    key: impl Fn(&KeyDownEvent, &ScrollHandle, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    SelectionTree {
        tree: div()
            .id(label)
            .role(gpui::Role::Tree)
            .aria_label(label)
            .flex_1()
            .min_h_0()
            .pr(ui(TREE_GUTTER))
            .focus_visible(|s| s.bg(rgb(THEME.colors.selected()))),
        rows,
        key: Box::new(key),
        viewport: TreeViewport {
            selected_key: None,
            selected: selection.map(|(i, _)| i),
            height,
            has_detail: selection.is_some_and(|(_, detail)| detail),
            focused: None,
        },
    }
}

type TreeKey = Box<dyn Fn(&KeyDownEvent, &ScrollHandle, &mut Window, &mut App)>;

#[derive(IntoElement)]
struct SelectionTree {
    tree: Stateful<Div>,
    rows: Vec<(ElementId, Div)>,
    key: TreeKey,
    viewport: TreeViewport,
}

#[derive(Clone, Default)]
struct TreeViewport {
    selected: Option<usize>,
    selected_key: Option<ElementId>,
    focused: Option<(usize, gpui::WeakFocusHandle)>,
    height: f32,
    has_detail: bool,
}

impl TreeViewport {
    fn selection_changed(&self, previous: &Self) -> bool {
        self.selected != previous.selected || self.selected_key != previous.selected_key
    }

    fn reveal_after(&self, previous: &Self, keyboard: bool) -> Option<usize> {
        let focused_row = self.focused.as_ref().map(|(index, _)| *index);
        if self.selection_changed(previous) {
            self.selected
        } else if self.height < previous.height || (self.has_detail && !previous.has_detail) {
            focused_row.or(self.selected)
        } else if keyboard && self.focused != previous.focused {
            focused_row
        } else {
            None
        }
    }
}

// GPUI aligns oversized items to the top. While a detail control owns
// focus, align the bottom of the group instead so the control stays visible.
fn reveal_detail(scroll: &ScrollHandle, index: usize) {
    let view = scroll.bounds();
    let Some(group) = scroll
        .bounds_for_item(index)
        .filter(|group| group.size.height > view.size.height)
    else {
        scroll.scroll_to_item(index);
        return;
    };
    let mut offset = scroll.offset();
    offset.y = view.bottom() - group.bottom();
    scroll.set_offset(offset);
}

impl RenderOnce for SelectionTree {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Copies of the tree share selection but can have different viewport sizes.
        let tree_focus = window
            .use_state(cx, |_, cx| cx.focus_handle().tab_stop(true))
            .read(cx)
            .clone();
        let mut viewport = self.viewport;
        viewport.selected_key = viewport.selected.map(|i| self.rows[i].0.clone());
        let mut focused_row = None;
        let mut selected_row = None;
        let tree =
            self.tree
                .track_focus(&tree_focus)
                .children(self.rows.into_iter().enumerate().map(|(i, (key, row))| {
                    let focus = window.use_keyed_state(key, cx, |_, cx| cx.focus_handle());
                    let handle = focus.read(cx);
                    if viewport.selected == Some(i) {
                        selected_row = Some(handle.clone());
                    }
                    if handle.contains_focused(window, cx) {
                        focused_row = Some((i, handle.clone()));
                    }
                    row.track_focus(handle)
                }));
        // A focused tree points at its active descendant. Track the actual
        // control too, since Tab can move between controls on the same row.
        let focus_index = if tree_focus.is_focused(window) {
            viewport.selected
        } else {
            focused_row.as_ref().map(|(index, _)| *index)
        };
        viewport.focused = focus_index.zip(window.focused(cx).map(|handle| handle.downgrade()));
        let state = window.use_state(cx, |_, _| {
            (
                ScrollHandle::new(),
                std::cell::Cell::new(TreeViewport::default()),
            )
        });
        let (scroll, previous) = state.read(cx);
        let previous = previous.replace(viewport.clone());
        let scroll = scroll.clone();
        if let Some(index) = viewport.reveal_after(&previous, window.last_input_was_keyboard()) {
            let detail_focused = viewport.has_detail
                && viewport.selected == Some(index)
                && focused_row.as_ref().is_some_and(|(i, _)| *i == index);
            if !detail_focused {
                scroll.scroll_to_item(index);
            } else if viewport.height == previous.height {
                reveal_detail(&scroll, index);
            } else {
                // A resize changes the scroll bounds during layout.
                let scroll = scroll.clone();
                window.defer(cx, move |window, _| {
                    reveal_detail(&scroll, index);
                    window.refresh();
                });
            }
        }

        // The tree reports its active descendant to screen readers. A row is
        // only a focus group for its controls. Leave an old control on capture.
        if let Some((_, row)) = focused_row.filter(|(index, row)| {
            row.is_focused(window)
                || (viewport.selection_changed(&previous) && viewport.selected != Some(*index))
        }) {
            let tree = tree_focus.clone();
            window.defer(cx, move |window, cx| {
                if row.contains_focused(window, cx) {
                    window.focus(&tree, cx);
                }
            });
        }

        let context_focus = tree_focus.clone();
        let tree = tree.capture_any_mouse_down(move |event, window, cx| {
            if event.button == gpui::MouseButton::Right {
                window.focus(&context_focus, cx);
            }
        });
        let drag_scroll = scroll.clone();
        let tree = tree.on_drag_move::<TreeDrag>(move |event, window, _| {
            let bounds = event.bounds;
            let position = event.event.position;
            if !bounds.contains(&position) {
                return;
            }
            let edge = gpui::px(8.);
            let mut offset = drag_scroll.offset();
            if position.y < bounds.top() + edge {
                offset.y += edge;
            } else if position.y > bounds.bottom() - edge {
                offset.y -= edge;
            } else {
                return;
            }
            drag_scroll.set_offset(offset);
            window.refresh();
        });
        let navigation_scroll = scroll.clone();
        let tree = tree.on_key_down(move |event, window, cx| {
            // Start Tab at the active row's eye or recovery controls. Arrow
            // navigation keeps focus on the tree between key events.
            if event.keystroke.key == "tab"
                && !event.is_held
                && !event.keystroke.modifiers.modified()
                && tree_focus.is_focused(window)
            {
                if let Some(row) = &selected_row {
                    window.focus(row, cx);
                    crate::tab_focus(false, window, cx);
                    cx.stop_propagation();
                    window.prevent_default();
                }
                return;
            }

            let navigation = matches!(
                event.keystroke.key.as_str(),
                "up" | "down" | "home" | "end" | "left" | "right"
            );
            if navigation || tree_focus.is_focused(window) {
                if navigation {
                    window.focus(&tree_focus, cx);
                }
                (self.key)(event, &navigation_scroll, window, cx);
            }
        });
        crate::tracked_scrollable(tree, &scroll)
    }
}

pub fn tree_value(width: f32) -> Div {
    div()
        .w(ui(width))
        .flex_none()
        .border_l_1()
        .border_color(rgb(THEME.colors.base))
        .text_size(ui(THEME.font.compact))
        .text_right()
}

pub fn tree_actions() -> Div {
    crate::row()
        .h(ui(21.))
        .bg(rgb(THEME.colors.surface))
        .border_y_1()
        .border_color(rgb(THEME.colors.base))
        .px(ui(5.))
        .gap(ui(4.))
        .whitespace_nowrap()
}

pub fn tree_action(id: &'static str, label: &'static str) -> gpui_base::Button {
    crate::button(id, label)
        .px(ui(5.))
        .border_0()
        .bg(rgb(THEME.colors.surface))
        .focus_visible(|s| {
            s.bg(rgb(THEME.colors.focus()))
                .text_color(rgb(THEME.colors.emphasis))
        })
}

pub struct TreeDrag(pub usize);

pub fn draggable_tree_item(
    row: Stateful<Div>,
    id: usize,
    label: impl Fn(usize, &mut App) -> String + 'static,
) -> Stateful<Div> {
    row.on_drag(TreeDrag(id), move |drag, offset, _, cx| {
        let label = label(drag.0, cx);
        cx.new(|_| DragPreview { label, offset })
    })
}

pub fn tree_drop_target(
    row: Div,
    drop: impl Fn(&TreeDrag, &mut Window, &mut App) + 'static,
) -> Div {
    row.drag_over::<TreeDrag>(|s, _, _, _| s.bg(rgb(THEME.colors.selected())))
        .on_drop(drop)
}

struct DragPreview {
    pub label: String,
    pub offset: gpui::Point<gpui::Pixels>,
}

impl Render for DragPreview {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        div()
            .pl(self.offset.x + gpui::px(8.))
            .pt(self.offset.y + gpui::px(8.))
            .child(
                crate::menu_surface()
                    .max_w(ui(220.))
                    .child(div().truncate().child(self.label.clone())),
            )
    }
}
