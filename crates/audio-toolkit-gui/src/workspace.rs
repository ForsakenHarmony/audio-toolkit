//! A project has one shared comparison and a set of independently resettable layouts.
use crate::layout::{presets, Layout, Pane};
use audio_toolkit_tiling::Tiling;

pub(crate) struct Workspace {
    pub project: String,
    tabs: Vec<Tab>,
    selected: usize,
}

struct Tab {
    name: String,
    custom: bool,
    tiling: Tiling<Pane>,
}

impl Tab {
    fn new(name: String, layout: Layout, custom: bool) -> Self {
        Self {
            name,
            custom,
            tiling: Tiling::new(layout),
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
            ("Compare", presets::compare()),
            ("Transfer", presets::transfer()),
            ("Impulse", presets::impulse()),
            ("Spectrum", presets::spectrum()),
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
        self.tiling().layout()
    }

    pub fn tiling(&self) -> &Tiling<Pane> {
        &self.tabs[self.selected].tiling
    }

    pub fn tiling_mut(&mut self) -> &mut Tiling<Pane> {
        &mut self.tabs[self.selected].tiling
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
            self.tiling_mut().cancel_drag();
            self.tiling_mut().restore();
            self.selected = index;
        }
    }

    pub fn duplicate(&mut self, height: f32) -> Rename {
        let previous = self.selected;
        let name = format!("{} copy", audio_toolkit_ui::utf16_prefix(self.name(), 35));
        let layout = self.layout().snapshot(height);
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
    use crate::layout::{viewport, TileId};
    use audio_toolkit_tiling::SplitId;

    #[test]
    fn copying_snapshots_current_dividers_focus_panes_and_fold_state() {
        let mut workspace = Workspace::default();
        let bounds = viewport(1440., 900.);
        let divider = |w: &Workspace| {
            w.layout()
                .geometry(bounds)
                .dividers
                .into_iter()
                .find(|divider| divider.id == SplitId::Named("Sidebar"))
                .unwrap()
        };
        let sidebar = divider(&workspace);
        let id = TileId(Pane::Magnitude as usize);
        workspace.tiling_mut().edit_layout(|source| {
            source.resize(sidebar, 33.);
            source.change_view(id, Pane::Phase);
            source.set_folded(TileId(Pane::History as usize), true);
            true
        });
        let original = workspace.layout().geometry(bounds).panes;
        workspace.tiling_mut().toggle_maximize();
        let target = workspace.duplicate(900.);
        assert_eq!(workspace.name(), "Compare copy");
        assert_eq!(workspace.layout().geometry(bounds).panes, original);
        workspace.rename(target, "  Tweaked  ");
        let copied = divider(&workspace);
        workspace
            .tiling_mut()
            .edit_layout(|copy| copy.resize(copied, 58.));
        assert_ne!(workspace.layout().geometry(bounds).panes, original);
        workspace
            .tiling_mut()
            .edit_layout(|copy| copy.reset_divider(SplitId::Named("Sidebar")));
        assert_eq!(workspace.layout().geometry(bounds).panes, original);
        workspace.tiling_mut().edit_layout(|copy| {
            copy.change_view(id, Pane::Rta);
            copy.set_folded(TileId(Pane::History as usize), false);
            true
        });
        workspace.select(0);
        assert_eq!(workspace.layout().active().unwrap().pane, Pane::Phase);
        assert_eq!(workspace.layout().geometry(bounds).panes, original);
        workspace.tiling_mut().reset();
        workspace.select(4);
        assert!(workspace
            .layout()
            .geometry(bounds)
            .panes
            .iter()
            .any(|(t, _)| t.pane == Pane::Phase));
        assert_eq!(workspace.layout().active().unwrap().pane, Pane::Rta);
        workspace.tiling_mut().reset();
        assert_eq!(workspace.name(), "Tweaked");
        assert_eq!(workspace.layout().geometry(bounds).panes, original);
    }

    #[test]
    fn rename_and_cancel_respect_the_original_target_after_a_tab_switch() {
        let mut workspace = Workspace::default();
        let copy = workspace.duplicate(900.);
        workspace.select(1);
        workspace.rename(copy, "Edited");
        assert_eq!(workspace.name(), "Transfer");
        assert_eq!(workspace.names().last(), Some("Edited"));
        let new_copy = workspace.duplicate(900.);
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
        let target = workspace.duplicate(900.);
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
        workspace.duplicate(900.);
        assert_eq!(workspace.name(), format!("{} copy", "🎸".repeat(17)));
        workspace.remove();
        assert_eq!(workspace.name(), "Spectrum");
    }
}
