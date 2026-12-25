use super::*;
use audio_toolkit_tiling::{Host, MenuTrigger, OpenMenu};
use audio_toolkit_ui::{MenuItem, MenuSpec};
use gpui::{Pixels, Point, Window};

#[derive(Clone, Copy)]
enum Command {
    Visibility(Row),
    Solo,
    Rename(Row),
    New,
    Group,
    Choose,
    Move(FolderId),
    Delete,
    CaptureHere(FolderId),
    Confirm(FolderId),
    Remove(FolderId),
    Cancel,
}

type Position = Point<Pixels>;

impl MeasurementWorkspace {
    fn group(&self, row: Row) -> Vec<usize> {
        match row {
            Row::Sweep(_) => self.project.selected_ids().to_vec(),
            Row::Folder(f) => self
                .project
                .sweeps()
                .iter()
                .filter(|s| s.folder == f)
                .map(|s| s.id)
                .collect(),
        }
    }

    fn any_visible(&self, ids: &[usize]) -> bool {
        ids.iter().any(|&i| {
            let s = self.project.sweep(i);
            s.measurement().is_some() && !s.hidden
        })
    }

    pub(super) fn toggle_group(&mut self, row: Row) {
        let group = self.group(row);
        let hide = self.any_visible(&group);
        for id in group {
            if self.project.sweep(id).hidden != hide {
                self.project.toggle_visibility(id);
            }
        }
    }

    pub(super) fn move_group(&mut self, folder: FolderId) {
        let ids = self.project.selected_ids().to_vec();
        self.project.move_to(&ids, folder);
        self.reveal_selection();
    }

    pub(super) fn context_menu(
        &mut self,
        tile: TileId,
        row: Option<Row>,
        pos: Position,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use Command::*;
        cx.stop_propagation();
        window.prevent_default();
        if self.project.busy() {
            return;
        }
        self.tiling_mut().focus(tile);
        let mut items = Vec::new();
        if let Some(row) = row {
            match row {
                Row::Sweep(i) => {
                    self.tree.folder_focus = None;
                    if !self.project.selected_ids().contains(&i) {
                        self.pick(i, false, false, false);
                    }
                }
                Row::Folder(f) => self.tree.folder_focus = Some(f),
            }
            let ids = self.group(row);
            if ids
                .iter()
                .any(|&i| self.project.sweep(i).measurement().is_some())
            {
                let label = if self.any_visible(&ids) {
                    "Hide traces"
                } else {
                    "Show traces"
                };
                items.push(MenuItem::new(label, Visibility(row)).shortcut("Space"));
            }
        }
        let rename = |row| MenuItem::new("Rename…", Rename(row)).shortcut("F2");
        match row {
            Some(row @ Row::Sweep(_)) => {
                if self.project.can_solo() {
                    items.push(MenuItem::new("Solo", Solo));
                }
                items.push(MenuItem::new("Move to…", Choose).shortcut("M"));
                let one = self.project.selected_ids().len() == 1;
                if one {
                    items.push(rename(row));
                }
                let label = if one { "Delete sweep" } else { "Delete sweeps" };
                items.push(
                    MenuItem::new(label, Delete)
                        .shortcut("Delete")
                        .separator_before(),
                );
            }
            _ => {
                if let Some(Row::Folder(f)) = row {
                    if f != self.project.destination() {
                        items.push(MenuItem::new("Capture here", CaptureHere(f)));
                    }
                }
                items.push(MenuItem::new("New folder…", New));
                if let Some(Row::Folder(f)) = row {
                    if f != FolderId::DEFAULT {
                        items.push(rename(Row::Folder(f)));
                        items.push(
                            MenuItem::new("Remove folder…", Confirm(f))
                                .shortcut("Delete")
                                .separator_before(),
                        );
                    }
                }
            }
        }
        self.open_commands(tile, pos, 180., items, window, cx);
    }

    pub(super) fn move_menu(
        &mut self,
        tile: TileId,
        pos: Position,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut items: Vec<_> = self
            .project
            .folders()
            .iter()
            .map(|f| {
                MenuItem::new(f.name.clone(), Command::Move(f.id))
                    .selector(format!("move-folder-{}", f.id.0))
            })
            .collect();
        items.push(MenuItem::new("New folder…", Command::Group).separator_before());
        self.open_commands(tile, pos, 220., items, window, cx);
    }

    pub(super) fn confirm_remove(
        &mut self,
        tile: TileId,
        f: FolderId,
        pos: Position,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_commands(
            tile,
            pos,
            280.,
            vec![
                MenuItem::new("Cancel", Command::Cancel),
                MenuItem::new("Remove and keep sweeps in Measurements", Command::Remove(f)),
            ],
            window,
            cx,
        );
    }

    fn open_commands(
        &mut self,
        tile: TileId,
        pos: Position,
        width: f32,
        items: Vec<MenuItem<Command>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use Command::*;
        self.dismiss_menu();
        let previous = window.focused(cx);
        let spec = MenuSpec {
            label: "Project",
            width,
            items,
            highlighted: Some(0),
        };
        self.menu = Some(OpenMenu::with_window(
            MenuTrigger::Context(pos),
            spec,
            move |this: &mut Self, action, window, cx| {
                if let Some(focus) = &previous {
                    window.focus(focus, cx);
                }
                match action.unwrap_or(Cancel) {
                    Visibility(row) => this.toggle_group(row),
                    Solo => this.project.solo(),
                    Rename(row) => this.begin_name(tile, Some(row), vec![], window, cx),
                    New => this.begin_name(tile, None, vec![], window, cx),
                    Group => this.group_in_folder(tile, window, cx),
                    Choose => this.move_menu(tile, pos, window, cx),
                    Move(f) => this.move_group(f),
                    Delete => this.delete_sweeps(),
                    CaptureHere(f) => this.project.set_destination(f),
                    Confirm(f) => this.confirm_remove(tile, f, pos, window, cx),
                    Remove(f) => {
                        this.project.remove_folder(f);
                        this.tree.collapsed.remove(&f);
                        this.reveal_selection();
                    }
                    Cancel => {}
                }
            },
            window,
            cx,
        ));
    }
}
