use super::{folders::Folder, FolderId, MeasurementId, Project, SweepRow};
use audio_toolkit_project::{MeasurementDetails, ProjectError, RemovedSweep};
use audio_toolkit_tiling::{EditHistory, HistoryState};

pub(super) type History = EditHistory<Edit>;

// The inverse of an edit owns only the values it replaced. A recording only
// enters the history while its sweep is absent from the project.
pub(super) enum Edit {
    Name(usize, Option<String>),
    Details(usize, MeasurementDetails),
    FolderName(FolderId, String),
    Move(Vec<(usize, FolderId)>),
    Remove(FolderId, Vec<(usize, FolderId)>),
    Insert(Folder, Vec<(usize, FolderId)>),
    Restore(Vec<(SweepRow, RemovedSweep)>, usize),
    Delete(Vec<usize>, Option<usize>),
}

impl Project {
    pub(super) fn deleted_colors(&self) -> impl Iterator<Item = (u32, bool)> + '_ {
        self.history.undo_steps().flat_map(|edit| {
            let deleted: &[(SweepRow, RemovedSweep)] = match edit {
                Edit::Restore(items, _) => items,
                _ => &[],
            };
            deleted.iter().map(|(s, _)| (s.color, false))
        })
    }

    pub fn history(&self) -> HistoryState {
        self.history.state()
    }

    pub fn undo(&mut self) {
        if !self.busy() {
            let mut history = std::mem::take(&mut self.history);
            history.undo(|edit| self.apply_edit(edit));
            self.history = history;
        }
    }

    pub fn redo(&mut self) {
        if !self.busy() {
            let mut history = std::mem::take(&mut self.history);
            history.redo(|edit| self.apply_edit(edit));
            self.history = history;
        }
    }

    pub fn set_details(
        &mut self,
        id: usize,
        details: MeasurementDetails,
    ) -> Result<(), ProjectError> {
        if self.details(id)? != &details {
            let previous = self.data.set_details(MeasurementId(id), details)?;
            self.history.record(Edit::Details(id, previous));
        }
        Ok(())
    }

    pub fn can_delete_selection(&self) -> bool {
        !self.busy()
            && !self.selected_ids.is_empty()
            && !self
                .selected_ids
                .iter()
                .any(|&id| self.data.is_average_source(MeasurementId(id)))
    }

    pub fn delete_selection(&mut self, next: Option<usize>) {
        if !self.can_delete_selection() {
            return;
        }
        let restore = self.apply_edit(Edit::Delete(self.selected_ids.clone(), next));
        self.history.record(restore);
    }

    pub fn remove_folder(&mut self, id: FolderId) {
        if self.busy() || id == FolderId::DEFAULT {
            return;
        }
        let restore = self.apply_edit(Edit::Remove(id, vec![]));
        self.history.record(restore);
    }

    fn swap_locations(&mut self, locations: &mut [(usize, FolderId)]) {
        for (id, folder) in locations {
            std::mem::swap(&mut self.sweep_mut(*id).folder, folder);
        }
    }

    fn apply_edit(&mut self, edit: Edit) -> Edit {
        use Edit::*;
        match edit {
            Details(id, details) => Details(
                id,
                self.data.set_details(MeasurementId(id), details).unwrap(),
            ),
            Name(id, name) => Name(id, self.data.rename(MeasurementId(id), name).unwrap()),
            FolderName(id, name) => {
                let f = self.folders.list.iter_mut().find(|f| f.id == id).unwrap();
                FolderName(id, std::mem::replace(&mut f.name, name))
            }
            Move(mut locations) => {
                self.swap_locations(&mut locations);
                Move(locations)
            }
            Remove(id, mut locations) => {
                let index = self.folders.list.iter().position(|f| f.id == id).unwrap();
                let folder = self.folders.list.remove(index);
                // Undoing a group restores its old parents. Later captures have
                // no previous parent, so keep them in Measurements.
                self.swap_locations(&mut locations);
                for s in &mut self.sweeps {
                    if s.folder == id {
                        locations.push((s.id, id));
                        s.folder = FolderId::DEFAULT;
                    }
                }
                Insert(folder, locations)
            }
            Insert(folder, mut locations) => {
                let id = folder.id;
                let index = self.folders.list.partition_point(|f| f.id.0 < id.0);
                self.folders.list.insert(index, folder);
                self.swap_locations(&mut locations);
                Remove(id, locations)
            }
            Delete(ids, next) => {
                let primary = self
                    .selection
                    .filter(|id| ids.contains(id))
                    .unwrap_or(ids[0]);
                let removed = self
                    .sweeps
                    .extract_if(.., |s| ids.contains(&s.id))
                    .map(|row| {
                        let removed = self
                            .data
                            .remove_sweep(MeasurementId(row.id))
                            .expect("independent sweep");
                        (row, removed)
                    })
                    .collect();
                self.selection = next
                    .filter(|id| self.position(*id).is_some())
                    .or_else(|| self.sweeps.first().map(|s| s.id));
                self.selected_ids = self.selection.into_iter().collect();
                Restore(removed, primary)
            }
            Restore(sweeps, primary) => {
                let next = self.selection;
                let ids: Vec<_> = sweeps.iter().map(|(s, _)| s.id).collect();
                for (row, removed) in sweeps.into_iter().rev() {
                    self.data.restore_sweep(removed).unwrap();
                    self.sweeps.push(row);
                }
                self.sweeps
                    .sort_by_key(|row| row.project_position(&self.data));
                self.select_many(primary, ids.clone());
                Delete(ids, next)
            }
        }
    }
}
