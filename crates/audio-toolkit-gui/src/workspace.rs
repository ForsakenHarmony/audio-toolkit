//! A project has one shared comparison and a set of independently resettable layouts.
use crate::layout::{Layout, Tile, TileId};

pub(crate) struct Workspace {
    pub project: String,
    tabs: Vec<Tab>,
    selected: usize,
}

struct Tab {
    name: String,
    custom: bool,
    initial: Layout,
    undo: Vec<UndoStep>,
    layout: Layout,
}

enum UndoStep {
    Layout(Layout),
    PlotSettings(Tile),
}

impl Tab {
    fn record(&mut self, step: UndoStep) {
        if self.undo.len() == 40 {
            self.undo.remove(0);
        }
        self.undo.push(step);
    }

    fn new(name: String, layout: Layout, custom: bool) -> Self {
        Self {
            name,
            custom,
            initial: layout.clone(),
            undo: Vec::new(),
            layout,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Rename {
    Project,
    Layout { tab: usize },
    Copy { tab: usize, previous: usize },
}

impl Default for Workspace {
    fn default() -> Self {
        let tabs = [
            ("Compare", Layout::default()),
            ("Transfer", Layout::transfer()),
            ("Impulse", Layout::impulse()),
            ("Spectrum", Layout::spectrum()),
        ]
        .into_iter()
        .map(|(name, layout)| Tab::new(name.into(), layout, false))
        .collect();
        Self {
            project: "Monitor 02".into(),
            tabs,
            selected: 0,
        }
    }
}

impl Workspace {
    pub fn layout(&self) -> &Layout {
        &self.tabs[self.selected].layout
    }

    pub fn layout_mut(&mut self) -> &mut Layout {
        &mut self.tabs[self.selected].layout
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn names(&self) -> impl ExactSizeIterator<Item = &str> {
        self.tabs.iter().map(|tab| tab.name.as_str())
    }

    pub fn name(&self) -> &str {
        &self.tabs[self.selected].name
    }

    pub fn title(&self) -> String {
        format!("{} · {} · Audio Toolkit", self.project, self.name())
    }

    pub fn select(&mut self, index: usize) {
        if index != self.selected {
            self.layout_mut().maximized = None;
            self.selected = index;
        }
    }

    pub fn duplicate(&mut self, compact: bool) -> Rename {
        let previous = self.selected;
        let name = format!("{} copy", audio_toolkit_ui::utf16_prefix(self.name(), 35));
        let layout = self.layout().snapshot(compact);
        self.tabs.push(Tab::new(name, layout, true));
        self.select(self.tabs.len() - 1);
        Rename::Copy {
            tab: self.selected,
            previous,
        }
    }

    pub fn custom(&self) -> bool {
        self.tabs[self.selected].custom
    }

    pub fn remove(&mut self) {
        if self.custom() {
            self.tabs.remove(self.selected);
            self.selected = self.selected.saturating_sub(1);
        }
    }

    pub fn remember(&mut self) {
        let tab = &mut self.tabs[self.selected];
        let mut previous = tab.layout.clone();
        previous.maximized = None;
        tab.record(UndoStep::Layout(previous));
    }

    /// Setting changes are independent of docking, focus and maximization.
    pub fn edit_plot(&mut self, id: TileId, change: impl FnOnce(&mut Tile)) {
        let tab = &mut self.tabs[self.selected];
        let Some(previous) = tab.layout.tile(id) else {
            return;
        };
        let mut next = previous;
        change(&mut next);
        if next != previous {
            tab.record(UndoStep::PlotSettings(previous));
            tab.layout.edit_tile(id, |tile| *tile = next);
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.tabs[self.selected].undo.is_empty()
    }

    pub fn undo(&mut self) {
        let tab = &mut self.tabs[self.selected];
        match tab.undo.pop() {
            Some(UndoStep::Layout(layout)) => tab.layout = layout,
            Some(UndoStep::PlotSettings(previous)) => {
                tab.layout.edit_tile(previous.id, |tile| *tile = previous);
            }
            None => {}
        }
    }

    pub fn reset(&mut self) {
        self.remember();
        let tab = &mut self.tabs[self.selected];
        tab.layout = tab.initial.clone();
    }

    pub fn rename(&mut self, target: Rename, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            if let Rename::Copy { tab, previous } = target {
                self.tabs.remove(tab);
                if self.selected == tab {
                    self.selected = previous;
                } else if self.selected > tab {
                    self.selected -= 1;
                }
            }
            return;
        }
        match target {
            Rename::Project => self.project = name.into(),
            Rename::Layout { tab } | Rename::Copy { tab, .. } => self.tabs[tab].name = name.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{Pane, Rect, SplitId, TileId};

    #[test]
    fn copying_snapshots_current_dividers_focus_panes_and_fold_state() {
        let mut workspace = Workspace::default();
        let bounds = Rect::workspace(1440., 900.);
        let divider = |w: &Workspace| {
            w.layout()
                .geometry(bounds)
                .dividers
                .into_iter()
                .find(|divider| divider.id == SplitId::Sidebar)
                .unwrap()
        };
        let sidebar = divider(&workspace);
        let source = workspace.layout_mut();
        source.resize(sidebar, 33.);
        let id = TileId(Pane::Magnitude as usize);
        source.change_view(id, Pane::Phase);
        source.fold_history = Some(true);
        let original = source.geometry(bounds).panes;
        source.toggle_maximize(id);
        let target = workspace.duplicate(false);
        assert_eq!(workspace.name(), "Compare copy");
        assert_eq!(workspace.layout().geometry(bounds).panes, original);
        workspace.rename(target, "  Tweaked  ");
        let copied = divider(&workspace);
        workspace.layout_mut().resize(copied, 58.);
        assert_ne!(workspace.layout().geometry(bounds).panes, original);
        workspace.layout_mut().reset_divider(SplitId::Sidebar);
        assert_eq!(workspace.layout().geometry(bounds).panes, original);

        workspace.layout_mut().change_view(id, Pane::Rta);
        workspace.layout_mut().fold_history = Some(false);
        workspace.select(0);
        assert_eq!(workspace.layout().active().unwrap().pane, Pane::Phase);
        assert_eq!(workspace.layout().geometry(bounds).panes, original);
        workspace.reset();
        workspace.select(4);
        assert!(workspace
            .layout()
            .geometry(bounds)
            .panes
            .iter()
            .any(|(t, _)| t.pane == Pane::Phase));
        assert_eq!(workspace.layout().active().unwrap().pane, Pane::Rta);
        workspace.reset();
        assert_eq!(workspace.name(), "Tweaked");
        assert_eq!(workspace.layout().geometry(bounds).panes, original);
    }

    #[test]
    fn rename_and_cancel_respect_the_original_target_after_a_tab_switch() {
        let mut workspace = Workspace::default();
        let copy = workspace.duplicate(false);
        workspace.select(1);
        workspace.rename(copy, "Edited");
        assert_eq!(workspace.name(), "Transfer");
        assert_eq!(workspace.names().last(), Some("Edited"));
        let new_copy = workspace.duplicate(false);
        workspace.select(4);
        workspace.rename(new_copy, "");
        assert_eq!(workspace.name(), "Edited");
        assert_eq!(workspace.names().len(), 5);
    }

    #[test]
    fn cancelling_copy_restores_origin_and_only_copies_can_be_removed() {
        let mut workspace = Workspace::default();
        workspace.select(1);
        workspace.remove();
        assert_eq!(workspace.name(), "Transfer");
        let target = workspace.duplicate(false);
        workspace.rename(target, "   ");
        assert_eq!(workspace.name(), "Transfer");
        assert_eq!(workspace.names().len(), 4);
        let name = "🎸".repeat(20);
        workspace.rename(
            Rename::Layout {
                tab: workspace.selected(),
            },
            &name,
        );
        workspace.duplicate(false);
        assert_eq!(workspace.name(), format!("{} copy", "🎸".repeat(17)));
        workspace.remove();
        assert_eq!(workspace.name(), "Spectrum");
    }
}
