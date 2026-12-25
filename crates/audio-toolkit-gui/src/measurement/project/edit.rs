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
    pub(super) error: Option<&'static str>,
    _blur: Subscription,
}

impl MeasurementWorkspace {
    pub(super) fn group_in_folder(
        &mut self,
        tile: TileId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.begin_name(tile, None, self.project.selected_ids().to_vec(), window, cx);
    }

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
        let blur = Self::on_name_blur(&focus, window, cx, |this, window, cx| {
            this.finish_name(false, window, cx);
        });
        self.tree.editing = Some(Editing {
            tile,
            row,
            group,
            input,
            previous: window.focused(cx),
            original: name,
            error: None,
            _blur: blur,
        });
        window.focus(&focus, cx);
        cx.notify();
    }

    pub(super) fn name_editor(&self, edit: &Editing, cx: &mut Context<Self>) -> Div {
        let focus = edit.input.read(cx).focus_handle(cx);
        Self::name_input(
            &edit.input,
            edit.previous.as_ref().unwrap_or(&self.focus),
            Self::finish_name,
            cx,
        )
        .on_mouse_down(gpui::MouseButton::Right, move |_, window, cx| {
            window.focus(&focus, cx);
            cx.stop_propagation();
        })
        .when_some(edit.error, |row, message| {
            row.child(
                div()
                    .debug_selector(|| "folder-name-error".into())
                    .text_color(rgb(THEME.plot.reference))
                    .child(message),
            )
        })
    }

    fn finish_name(&mut self, cancel: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(mut edit) = self.tree.editing.take() else {
            return true;
        };
        cx.notify();
        if cancel {
            return true;
        }
        let name = edit.input.read(cx).text().trim();
        if !matches!(edit.row, Some(Row::Sweep(_))) {
            if name.is_empty() {
                edit.error = Some("Enter a folder name");
            } else if (edit.row.is_none() || name != edit.original)
                && self.project.folder_name_taken(name)
            {
                edit.error = Some("Name already in use");
            } else {
                edit.error = None;
            }
            if edit.error.is_some() {
                // A context click can focus the tree before the editor validates.
                window.focus(&edit.input.read(cx).focus_handle(cx), cx);
                self.tree.editing = Some(edit);
                return false;
            }
        }
        if let Some(row) = edit.row {
            if name != edit.original {
                self.project.rename(row, name);
            }
        } else if let Some(f) = self.project.create_folder(name, &edit.group) {
            if edit.group.is_empty() {
                self.tree.folder_focus = Some(f);
            } else {
                self.reveal_selection();
            }
        }
        true
    }
}
