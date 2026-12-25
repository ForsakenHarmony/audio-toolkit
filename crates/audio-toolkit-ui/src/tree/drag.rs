use audio_toolkit_theme::{ui, THEME};
use gpui::{div, prelude::*, rgb, App, Div, Stateful, Window};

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
