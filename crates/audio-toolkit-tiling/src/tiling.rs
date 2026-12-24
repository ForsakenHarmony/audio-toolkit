use crate::{divider::Resize, dock_overlay::DockDrag, Layout, Pane, TileId};

/// One independently resettable layout, including its undo history and pointer interactions.
pub struct Tiling<P: Pane> {
    pub(crate) layout: Layout<P>,
    initial: Layout<P>,
    undo: Vec<UndoStep<P>>,
    redo: Vec<UndoStep<P>>,
    pub(crate) docking: Option<DockDrag<P>>,
    pub(crate) resize: Option<Resize>,
}

enum UndoStep<P: Pane> {
    Layout(Layout<P>),
    Settings(TileId, P::Settings),
}

impl<P: Pane> Tiling<P> {
    pub fn new(layout: Layout<P>) -> Self {
        Self {
            initial: layout.clone(),
            layout,
            undo: Vec::new(),
            redo: Vec::new(),
            docking: None,
            resize: None,
        }
    }

    pub fn layout(&self) -> &Layout<P> {
        &self.layout
    }

    pub fn focus(&mut self, id: TileId) {
        if self.layout.tile(id).is_some() {
            self.layout.focused = Some(id);
        }
    }

    pub fn toggle_maximize(&mut self) {
        if let Some(id) = self.layout.focused {
            self.layout.toggle_maximize(id);
        }
    }

    pub fn restore(&mut self) -> bool {
        self.layout.maximized.take().is_some()
    }

    pub fn docking(&self) -> bool {
        self.docking.is_some()
    }

    pub fn dragging(&self) -> bool {
        self.docking() || self.resize.is_some()
    }

    pub fn cancel_drag(&mut self) -> bool {
        let active = self.dragging();
        self.docking = None;
        self.resize = None;
        active
    }

    fn record(&mut self, step: UndoStep<P>) {
        self.redo.clear();
        if self.undo.len() == 40 {
            self.undo.remove(0);
        }
        self.undo.push(step);
    }

    /// Edit a candidate layout. Return true to commit it as one undo step,
    /// or false to discard it and leave any in-progress drag untouched.
    pub fn edit_layout(&mut self, edit: impl FnOnce(&mut Layout<P>) -> bool) {
        let mut next = self.layout.clone();
        if edit(&mut next) {
            self.replace_layout(next);
        }
    }

    pub(crate) fn replace_layout(&mut self, next: Layout<P>) {
        // Cached dock targets contain complete snapshots of the old layout.
        self.cancel_drag();
        let previous = std::mem::replace(&mut self.layout, next);
        self.remember(previous);
    }

    pub(crate) fn remember(&mut self, mut previous: Layout<P>) {
        previous.maximized = None;
        self.record(UndoStep::Layout(previous));
    }

    /// Setting changes are independent of docking, focus and maximization.
    pub fn edit_settings(&mut self, id: TileId, change: impl FnOnce(&mut P::Settings)) {
        let Some(tile) = self.layout.tile(id) else {
            return;
        };
        let mut next = tile.settings;
        change(&mut next);
        if next != tile.settings {
            self.cancel_drag();
            self.record(UndoStep::Settings(id, tile.settings));
            self.layout.edit_tile(id, |tile| tile.settings = next);
        }
    }

    pub fn set_folded(&mut self, id: TileId, folded: bool) {
        if self.layout.can_fold(id) {
            self.edit_layout(|layout| layout.set_folded(id, folded));
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) {
        self.cancel_drag();
        if let Some(mut step) = self.undo.pop() {
            step.swap(&mut self.layout);
            self.redo.push(step);
        }
    }

    pub fn redo(&mut self) {
        self.cancel_drag();
        if let Some(mut step) = self.redo.pop() {
            step.swap(&mut self.layout);
            self.undo.push(step);
        }
    }

    pub fn reset(&mut self) {
        self.replace_layout(self.initial.clone());
    }
}

impl<P: Pane> UndoStep<P> {
    fn swap(&mut self, current: &mut Layout<P>) {
        match self {
            Self::Layout(layout) => {
                current.maximized = None;
                std::mem::swap(current, layout);
            }
            Self::Settings(id, settings) => {
                current.edit_tile(*id, |tile| std::mem::swap(&mut tile.settings, settings));
            }
        }
    }
}
