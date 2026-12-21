//! Named layouts with independent tile state and undo history.
use audio_toolkit_tiling::{Layout, Pane, Tiling};

pub struct Workspace<P: Pane> {
    project: Option<String>,
    tabs: Vec<Tab<P>>,
    selected: usize,
}

struct Tab<P: Pane> {
    name: String,
    custom: bool,
    tiling: Tiling<P>,
}

impl<P: Pane> Tab<P> {
    fn new(name: String, layout: Layout<P>, custom: bool) -> Self {
        Self {
            name,
            custom,
            tiling: Tiling::new(layout),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Rename {
    Project,
    Layout { tab: usize },
    Copy { tab: usize, previous: usize },
}

impl<P: Pane> Workspace<P> {
    pub fn new(
        project: Option<&str>,
        layouts: impl IntoIterator<Item = (&'static str, Layout<P>)>,
    ) -> Self {
        let tabs: Vec<_> = layouts
            .into_iter()
            .map(|(name, layout)| Tab::new(name.into(), layout, false))
            .collect();
        assert!(!tabs.is_empty(), "a workspace needs an initial layout");
        Self {
            project: project.map(str::to_owned),
            tabs,
            selected: 0,
        }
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
        match self.project() {
            Some(project) => format!("{project} · {} · Audio Toolkit", self.name()),
            None => format!("{} · Audio Toolkit", self.name()),
        }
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
            Rename::Project => self.project = Some(name.into()),
            Rename::Layout { tab } | Rename::Copy { tab, .. } => self.tabs[tab].name = name.into(),
        }
    }
}
