use super::*;
use audio_toolkit_shell::WorkspaceHost;
use audio_toolkit_ui::{EditorStyle, InlineEditor};
use gpui::{Entity, FocusHandle, Focusable, Subscription, Window};

pub(in crate::measurement) struct Editing {
    pub(super) tile: TileId,
    pub(super) row: Option<Row>,
    group: Vec<usize>,
    input: Entity<InlineEditor>,
    previous: Option<FocusHandle>,
    original: String,
    _blur: Subscription,
}

impl MeasurementWorkspace {
    pub(super) fn begin_name(
        &mut self,
        tile: TileId,
        row: Option<Row>,
        group: Vec<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = match row {
            Some(Row::Sweep(id)) => self
                .project
                .sweep(id)
                .name
                .clone()
                .unwrap_or_else(|| self.project.label(id)),
            Some(Row::Folder(f)) => self.project.folder(f).name.clone(),
            None => self.project.new_folder_name(),
        };
        let style = EditorStyle::Text {
            left: 4.,
            right: 4.,
            max_width: gpui::relative(1.),
        };
        let input = cx.new(|cx| InlineEditor::new("project-editor", "Name", &name, style, 64, cx));
        let focus = input.read(cx).focus_handle(cx);
        let blur = cx.on_blur(&focus, window, |this, _, cx| this.finish_name(false, cx));
        self.tree.editing = Some(Editing {
            tile,
            row,
            group,
            input,
            previous: window.focused(cx),
            original: name,
            _blur: blur,
        });
        window.focus(&focus, cx);
        cx.notify();
    }

    pub(super) fn name_editor(&self, edit: &Editing, cx: &mut Context<Self>) -> Div {
        Self::name_input(
            &edit.input,
            edit.previous.as_ref().unwrap_or(&self.focus),
            |this, cancel, _, cx| this.finish_name(cancel, cx),
            cx,
        )
        .debug_selector(|| "project-editor".into())
    }

    fn finish_name(&mut self, cancel: bool, cx: &mut Context<Self>) {
        let Some(edit) = self.tree.editing.take() else {
            return;
        };
        if !cancel {
            let name = edit.input.read(cx).text();
            if let Some(row) = edit.row {
                if name.trim() != edit.original {
                    self.project.rename(row, name);
                }
            } else if let Some(f) = self.project.create_folder(name, &edit.group) {
                if edit.group.is_empty() {
                    self.tree.folder_focus = Some(f);
                } else {
                    self.reveal_selection();
                }
            }
        }
        cx.notify();
    }
}
