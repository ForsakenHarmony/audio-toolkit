//! Order the active layout's edits alongside edits shared across layouts.
use std::sync::atomic::{AtomicU64, Ordering};

fn sequence() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

pub struct EditHistory<T> {
    undo: Vec<(u64, T)>,
    redo: Vec<(u64, T)>,
    last_edit: u64,
}

impl<T> Default for EditHistory<T> {
    fn default() -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            last_edit: 0,
        }
    }
}

#[derive(Default, Clone, Copy)]
pub struct HistoryState {
    pub undo: Option<u64>,
    pub redo: Option<u64>,
    pub last_edit: u64,
}

impl HistoryState {
    /// Making a new edit in either history invalidates the combined redo path.
    pub fn redo_after(self, last_edit: u64) -> Option<u64> {
        self.redo.filter(|seq| *seq > last_edit)
    }
}

impl<T> EditHistory<T> {
    pub fn state(&self) -> HistoryState {
        HistoryState {
            undo: self.undo.last().map(|e| e.0),
            redo: self.redo.last().map(|e| e.0),
            last_edit: self.last_edit,
        }
    }

    pub fn undo_steps(&self) -> impl Iterator<Item = &T> {
        self.undo.iter().map(|(_, step)| step)
    }

    pub fn record(&mut self, step: T) {
        self.redo.clear();
        if self.undo.len() == 40 {
            self.undo.remove(0);
        }
        self.last_edit = sequence();
        self.undo.push((self.last_edit, step));
    }

    pub fn undo(&mut self, apply: impl FnOnce(T) -> T) {
        if let Some((_, step)) = self.undo.pop() {
            self.redo.push((sequence(), apply(step)));
        }
    }

    pub fn redo(&mut self, apply: impl FnOnce(T) -> T) {
        if let Some((_, step)) = self.redo.pop() {
            self.undo.push((sequence(), apply(step)));
        }
    }
}
