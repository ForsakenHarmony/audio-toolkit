use super::*;
use gpui::{KeyDownEvent, ScrollHandle, Window};

impl MeasurementWorkspace {
    pub(super) fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        for f in self.project.folders() {
            rows.push(Row::Folder(f.id));
            if !self.tree.collapsed.contains(&f.id) {
                rows.extend(
                    self.project
                        .sweeps()
                        .iter()
                        .filter(|s| s.folder == f.id)
                        .map(|s| Row::Sweep(s.id)),
                );
            }
        }
        rows
    }

    pub(super) fn parent(&self, row: Row) -> FolderId {
        match row {
            Row::Folder(f) => f,
            Row::Sweep(i) => self.project.sweep(i).folder,
        }
    }

    pub(in crate::measurement) fn selected_collapsed(&self) -> bool {
        self.project
            .selected()
            .is_some_and(|s| self.tree.collapsed.contains(&s.folder))
    }

    pub(super) fn cursor(&self) -> Row {
        if let Some(f) = self.tree.folder_focus {
            return Row::Folder(f);
        }
        match self.project.selected() {
            Some(s) if self.selected_collapsed() => Row::Folder(s.folder),
            Some(s) => Row::Sweep(s.id),
            None => Row::Folder(FolderId::DEFAULT),
        }
    }

    pub(in crate::measurement) fn reveal_selection(&mut self) {
        self.tree.folder_focus = None;
        self.tree.anchor = None;
        for &id in self.project.selected_ids() {
            self.tree.collapsed.remove(&self.project.sweep(id).folder);
        }
    }

    pub(super) fn toggle_folder(&mut self, f: FolderId) {
        let opening = self.tree.collapsed.remove(&f);
        if !opening {
            self.tree.collapsed.insert(f);
            self.project.collapse_selection(f);
        }
        self.tree.anchor = None;
        self.tree.folder_focus =
            if opening && self.project.selected().is_some_and(|s| s.folder == f) {
                None
            } else {
                Some(f)
            };
    }

    fn visible_ids(&self) -> Vec<usize> {
        self.rows()
            .into_iter()
            .filter_map(|row| match row {
                Row::Sweep(i) => Some(i),
                _ => None,
            })
            .collect()
    }

    pub(super) fn pick(&mut self, id: usize, range: bool, add: bool, reveal: bool) {
        self.tree.folder_focus = None;
        if range {
            let ids = self.visible_ids();
            let anchor = self.tree.anchor.or(self.project.selection()).unwrap_or(id);
            let end = ids.iter().position(|i| *i == id).unwrap();
            let start = ids.iter().position(|i| *i == anchor).unwrap_or(end);
            self.tree.anchor = Some(ids[start]);
            self.project
                .select_many(id, ids[start.min(end)..=start.max(end)].to_vec());
            return;
        }
        self.tree.anchor = Some(id);
        if add && !self.selected_collapsed() {
            let mut group = self.project.selected_ids().to_vec();
            if group.contains(&id) {
                group.retain(|i| *i != id);
                if let Some(&next) = group.last() {
                    self.tree.anchor = Some(next);
                    self.project.select_many(next, group);
                }
            } else {
                group.push(id);
                self.project.select_many(id, group);
            }
        } else if reveal {
            self.project.select(id);
        } else {
            self.project.select_many(id, vec![id]);
        }
    }

    pub(super) fn delete_sweeps(&mut self) {
        let ids = self.visible_ids();
        let selected = self.project.selected_ids();
        if selected.iter().any(|id| !ids.contains(id)) {
            return;
        }
        let at = ids
            .iter()
            .position(|i| Some(*i) == self.project.selection())
            .unwrap_or(0);
        let next = ids[at..]
            .iter()
            .chain(ids[..at].iter().rev())
            .find(|id| !selected.contains(id))
            .copied();
        self.project.delete_selection(next);
        self.reveal_selection();
    }

    fn navigate(&mut self, key: &str, range: bool, scroll: &ScrollHandle) {
        let current = self.cursor();
        let rows = self.rows();
        let index = rows.iter().position(|row| *row == current).unwrap();
        let selectable =
            |row: &&Row| matches!(row, Row::Sweep(_)) || (!range && matches!(key, "up" | "down"));
        let target = match key {
            "home" => rows.iter().find(selectable),
            "end" => rows.iter().rev().find(selectable),
            "up" => rows[..index].iter().rev().find(selectable),
            _ => rows[index + 1..].iter().find(selectable),
        };
        if let Some(&row) = target {
            match row {
                Row::Folder(f) => self.tree.folder_focus = Some(f),
                Row::Sweep(i) => self.pick(i, range, false, false),
            }
            scroll.scroll_to_item(rows.iter().position(|r| *r == row).unwrap());
        }
    }

    pub(super) fn tree_key(
        &mut self,
        tile: TileId,
        event: &KeyDownEvent,
        scroll: &ScrollHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tree.editing.is_some() || cx.has_active_drag() {
            return;
        }
        let key = event.keystroke.key.as_str();
        let mods = event.keystroke.modifiers;
        let row = self.cursor();
        let folder = self.parent(row);
        let pos = scroll.bounds().center();
        let editable = !self.project.busy();
        match key {
            "a" if mods.control || mods.platform => {
                let ids = self.visible_ids();
                if let Some(&first) = ids.first() {
                    let primary = self
                        .project
                        .selection()
                        .filter(|i| ids.contains(i))
                        .unwrap_or(first);
                    self.tree.anchor = Some(first);
                    self.tree.folder_focus = None;
                    self.project.select_many(primary, ids);
                }
            }
            _ if mods.control || mods.platform || mods.alt => return,
            "f10" if mods.shift => self.context_menu(tile, Some(row), pos, window, cx),
            _ if self.project.is_empty() => return,
            "up" | "down" | "home" | "end" => self.navigate(key, mods.shift, scroll),
            "left" if !self.tree.collapsed.contains(&folder) => self.toggle_folder(folder),
            "right" if self.tree.collapsed.contains(&folder) => self.toggle_folder(folder),
            "right" if matches!(row, Row::Folder(_)) => self.navigate("down", false, scroll),
            "space" if !event.is_held => self.toggle_group(row),
            "enter" if matches!(row, Row::Folder(_)) => self.toggle_folder(folder),
            "f2" | "enter" if editable && row != Row::Folder(FolderId::DEFAULT) => {
                self.begin_name(tile, Some(row), vec![], window, cx)
            }
            "m" if editable && matches!(row, Row::Sweep(_)) => {
                self.move_menu(tile, pos, window, cx)
            }
            "delete" | "backspace" if editable && !event.is_held => match row {
                Row::Sweep(_) => self.delete_sweeps(),
                Row::Folder(f) if f != FolderId::DEFAULT => {
                    self.confirm_remove(tile, f, pos, window, cx)
                }
                _ => {}
            },
            _ => return,
        }
        cx.notify();
        cx.stop_propagation();
        window.prevent_default();
    }
}
