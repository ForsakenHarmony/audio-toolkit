use super::{history::Edit, Project, SweepItem};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FolderId(pub usize);

impl FolderId {
    pub const DEFAULT: Self = Self(0);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Folder(FolderId),
    Sweep(usize),
}

pub struct Folder {
    pub id: FolderId,
    pub name: String,
}

pub(super) struct Folders {
    pub list: Vec<Folder>,
    next: usize,
    destination: FolderId,
}

impl Default for Folders {
    fn default() -> Self {
        Self {
            list: vec![Folder {
                id: FolderId::DEFAULT,
                name: "Measurements".into(),
            }],
            next: 1,
            destination: FolderId::DEFAULT,
        }
    }
}

impl Project {
    pub fn folders(&self) -> &[Folder] {
        &self.folders.list
    }

    pub fn sweeps_in(&self, folder: FolderId) -> impl Iterator<Item = &SweepItem> {
        self.sweeps.iter().filter(move |s| s.folder == folder)
    }

    pub fn folder(&self, id: FolderId) -> &Folder {
        self.folders().iter().find(|f| f.id == id).unwrap()
    }

    pub fn destination(&self) -> FolderId {
        // Keep the choice while its folder is absent. Undo can restore the
        // folder, but must never override a later explicit choice.
        let id = self.folders.destination;
        if self.folders().iter().any(|f| f.id == id) {
            id
        } else {
            FolderId::DEFAULT
        }
    }

    pub fn set_destination(&mut self, id: FolderId) {
        if !self.busy() && self.folders().iter().any(|f| f.id == id) {
            self.folders.destination = id;
        }
    }

    pub fn label(&self, id: usize) -> String {
        let n = id + 1;
        match &self.sweep(id).name {
            Some(name) => format!("#{n} {name}"),
            None => format!("Sweep {n}"),
        }
    }

    pub fn folder_name_taken(&self, name: &str) -> bool {
        self.folders().iter().any(|f| f.name == name)
    }

    pub fn new_folder_name(&self) -> String {
        let mut name = "New folder".to_owned();
        let mut index = 2;
        while self.folder_name_taken(&name) {
            name = format!("New folder {index}");
            index += 1;
        }
        name
    }

    pub fn create_folder(&mut self, name: &str, ids: &[usize]) -> Option<FolderId> {
        let name = name.trim();
        if name.is_empty() || self.folder_name_taken(name) {
            return None;
        }
        let id = FolderId(self.folders.next);
        self.folders.next += 1;
        self.folders.list.push(Folder {
            id,
            name: name.into(),
        });
        let old = self.place(ids, id);
        self.history.record(Edit::Remove(id, old));
        Some(id)
    }

    pub fn rename(&mut self, row: Row, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        match row {
            Row::Folder(id) => {
                if id != FolderId::DEFAULT && !self.folder_name_taken(name) {
                    let f = self.folders.list.iter_mut().find(|f| f.id == id).unwrap();
                    let old = std::mem::replace(&mut f.name, name.into());
                    self.history.record(Edit::FolderName(id, old));
                }
            }
            Row::Sweep(id) => {
                if self.sweep(id).name.as_deref() != Some(name) {
                    let old = self.sweep_mut(id).name.replace(name.into());
                    self.history.record(Edit::Name(id, old));
                }
            }
        }
    }

    pub fn move_to(&mut self, ids: &[usize], folder: FolderId) {
        let old = self.place(ids, folder);
        if !old.is_empty() {
            self.history.record(Edit::Move(old));
        }
    }

    fn place(&mut self, ids: &[usize], folder: FolderId) -> Vec<(usize, FolderId)> {
        ids.iter()
            .filter_map(|&id| {
                let old = std::mem::replace(&mut self.sweep_mut(id).folder, folder);
                (old != folder).then_some((id, old))
            })
            .collect()
    }
}
