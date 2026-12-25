use super::*;
use audio_toolkit_ui::{draggable_tree_item, tree_drop_target, TreeDrag};
use gpui::{Stateful, Window};

impl MeasurementWorkspace {
    pub(super) fn drag_source(
        &self,
        row: Stateful<Div>,
        id: usize,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let view = cx.entity();
        draggable_tree_item(row, id, move |id, cx| {
            view.update(cx, |this, cx| {
                if !this.project.selected_ids().contains(&id) {
                    this.pick(id, false, false, false);
                }
                cx.notify();
                match this.project.selected_ids().len() {
                    1 => this.project.label(id),
                    n => format!("{n} sweeps"),
                }
            })
        })
    }

    pub(super) fn drop_target(
        &self,
        row: Div,
        tile: TileId,
        folder: Option<FolderId>,
        cx: &Context<Self>,
    ) -> Div {
        tree_drop_target(
            row,
            cx.listener(move |this, drag: &TreeDrag, window: &mut Window, cx| {
                if !this.project.busy() && this.project.selected_ids().contains(&drag.0) {
                    if let Some(f) = folder {
                        this.move_group(f);
                    } else {
                        this.begin_name(
                            tile,
                            None,
                            this.project.selected_ids().to_vec(),
                            window,
                            cx,
                        );
                    }
                }
                cx.notify();
            }),
        )
    }
}
