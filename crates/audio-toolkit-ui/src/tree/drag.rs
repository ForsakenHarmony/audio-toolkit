use audio_toolkit_theme::{ui, THEME};
use gpui::{div, prelude::*, rgb, App, Div, Stateful, Window};

pub struct TreeDrag(pub usize);

// GPUI shares the active drag across windows. Tree item IDs are local.
struct DragSource {
    window: gpui::AnyWindowHandle,
    preview: gpui::WeakEntity<DragPreview>,
}

impl gpui::Global for DragSource {}

impl TreeDrag {
    fn source(window: &Window, cx: &App) -> bool {
        cx.try_global::<DragSource>().is_some_and(|source| {
            source.window == window.window_handle() && source.preview.upgrade().is_some()
        })
    }

    pub fn active_in(window: &Window, cx: &App) -> bool {
        cx.has_active_drag() && Self::source(window, cx)
    }
}

pub fn draggable_tree_item(
    row: Stateful<Div>,
    id: usize,
    label: impl Fn(usize, &mut App) -> String + 'static,
) -> Stateful<Div> {
    row.on_drag(TreeDrag(id), move |drag, offset, window, cx| {
        let label = label(drag.0, cx);
        let window = window.window_handle();
        let preview = cx.new(|cx| {
            // A mouse-up in another window only invalidates that window.
            cx.on_release(move |_, cx| {
                cx.defer(move |cx| {
                    let _ = window.update(cx, |_, window, _| window.refresh());
                });
            })
            .detach();
            DragPreview { label, offset }
        });
        cx.set_global(DragSource {
            window,
            preview: preview.downgrade(),
        });
        preview
    })
}

pub fn tree_drop_target(
    row: Div,
    drop: impl Fn(&TreeDrag, &mut Window, &mut App) + 'static,
) -> Div {
    row.drag_over::<TreeDrag>(|s, _, window, cx| {
        if TreeDrag::source(window, cx) {
            s.bg(rgb(THEME.colors.selected()))
        } else {
            s
        }
    })
    .on_drop(move |drag: &TreeDrag, window, cx| {
        if TreeDrag::source(window, cx) {
            drop(drag, window, cx);
        }
    })
}

struct DragPreview {
    pub label: String,
    pub offset: gpui::Point<gpui::Pixels>,
}

impl Render for DragPreview {
    fn render(&mut self, window: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        if !TreeDrag::source(window, cx) {
            return div();
        }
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
