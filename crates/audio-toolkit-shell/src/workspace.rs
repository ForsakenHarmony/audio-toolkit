//! Named layouts with independent tile state and undo history.
use audio_toolkit_tiling::{Layout, Pane, Rect, Tiling, Viewport};

/// Leave room for an 80-unit plot and a compact form.
pub const COMPACT_CONTROLS: [f32; 2] = [84., 140.];

/// Keep the right-hand form usable when zoom leaves less room than the
/// usual plot minimum. The divider can still be moved independently.
pub fn controls_divider(viewport: Viewport, bounds: Rect) -> f32 {
    let controls = (viewport.width * 0.2).clamp(249., 310.);
    (bounds.w - controls)
        .max(350.)
        .min(bounds.w - 218.)
        .max(92.)
}

pub struct Workspace<P: Pane> {
    project: Option<String>,
    project_label: Option<String>,
    tabs: Vec<Tab<P>>,
    selected: usize,
    next_id: usize,
    previous_layout_edit: u64,
}

// An inline edit can outlive a change to the order or number of tabs.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct TabId(usize);

struct Tab<P: Pane> {
    id: TabId,
    name: String,
    custom: bool,
    tiling: Tiling<P>,
}

impl<P: Pane> Tab<P> {
    fn new(id: TabId, name: String, layout: Layout<P>, custom: bool) -> Self {
        Self {
            id,
            name,
            custom,
            tiling: Tiling::new(layout),
        }
    }
}

#[derive(PartialEq, Eq)]
pub enum Rename {
    Project,
    Layout { tab: TabId },
    Copy { tab: TabId, previous: TabId },
}

impl<P: Pane> Workspace<P> {
    pub fn new(
        project: Option<&str>,
        layouts: impl IntoIterator<Item = (&'static str, Layout<P>)>,
    ) -> Self {
        let tabs: Vec<_> = layouts
            .into_iter()
            .enumerate()
            .map(|(index, (name, layout))| Tab::new(TabId(index), name.into(), layout, false))
            .collect();
        assert!(!tabs.is_empty(), "a workspace needs an initial layout");
        Self {
            project: project.map(str::to_owned),
            project_label: None,
            next_id: tabs.len(),
            previous_layout_edit: 0,
            tabs,
            selected: 0,
        }
    }

    /// The window can distinguish projects that share the same editable name.
    pub fn set_project_label(&mut self, label: String) {
        self.project_label = Some(label);
    }

    pub fn project_label(&self) -> Option<&str> {
        self.project_label.as_deref().or(self.project())
    }

    pub fn project(&self) -> Option<&str> {
        self.project.as_deref()
    }

    pub fn layout(&self) -> &Layout<P> {
        self.tiling().layout()
    }

    pub fn tiling(&self) -> &Tiling<P> {
        &self.tabs[self.selected].tiling
    }

    pub fn tiling_mut(&mut self) -> &mut Tiling<P> {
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
        match self.project_label() {
            Some(project) => format!("{project} · {} · Audio Toolkit", self.name()),
            None => format!("{} · Audio Toolkit", self.name()),
        }
    }

    // A project redo invalidated by a layout edit stays invalid even after
    // switching away from that tab or closing it.
    pub(crate) fn last_layout_edit(&self) -> u64 {
        self.previous_layout_edit
            .max(self.tiling().history().last_edit)
    }

    pub fn select(&mut self, index: usize) {
        if index != self.selected {
            self.previous_layout_edit = self.last_layout_edit();
            self.tiling_mut().cancel_drag();
            self.tiling_mut().restore();
            self.selected = index;
        }
    }

    pub fn layout_rename(&self) -> Rename {
        Rename::Layout {
            tab: self.tabs[self.selected].id,
        }
    }

    pub fn duplicate(&mut self, height: f32) -> Rename {
        let previous = self.tabs[self.selected].id;
        let tab = TabId(self.next_id);
        self.next_id += 1;
        let name = format!("{} copy", audio_toolkit_ui::utf16_prefix(self.name(), 35));
        let layout = self.layout().snapshot(height);
        self.tabs.push(Tab::new(tab, name, layout, true));
        self.select(self.tabs.len() - 1);
        Rename::Copy { tab, previous }
    }

    pub fn custom(&self) -> bool {
        self.tabs[self.selected].custom
    }

    pub fn remove(&mut self) {
        self.remove_tab(self.selected, None);
    }

    fn remove_tab(&mut self, index: usize, return_to: Option<TabId>) {
        if !self.tabs[index].custom {
            return;
        }

        self.previous_layout_edit = self.last_layout_edit();
        self.tabs.remove(index);
        if self.selected == index {
            self.selected = return_to
                .and_then(|id| self.tabs.iter().position(|tab| tab.id == id))
                .unwrap_or_else(|| index.saturating_sub(1));
        } else if self.selected > index {
            self.selected -= 1;
        }
    }

    pub fn cancel_rename(&mut self, target: Rename) {
        if let Rename::Copy { tab, previous } = target {
            if let Some(index) = self.tabs.iter().position(|item| item.id == tab) {
                self.remove_tab(index, Some(previous));
            }
        }
    }

    pub fn rename(&mut self, target: Rename, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            self.cancel_rename(target);
            return;
        }
        match target {
            Rename::Project => self.project = Some(name.into()),
            Rename::Layout { tab } | Rename::Copy { tab, .. } => {
                if let Some(item) = self.tabs.iter_mut().find(|item| item.id == tab) {
                    item.name = name.into();
                }
            }
        }
    }
}
