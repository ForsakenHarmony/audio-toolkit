use crate::metrics::{FOOTER_HEIGHT, GUTTER, TITLE_BAR_HEIGHT};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Pane {
    Project,
    Inspector,
    Magnitude,
    Phase,
    History,
    Rta,
    Live,
    Transfer,
    Impulse,
}

impl Pane {
    pub const ALL: [Self; 9] = [
        Self::Project,
        Self::Inspector,
        Self::Magnitude,
        Self::Phase,
        Self::History,
        Self::Rta,
        Self::Live,
        Self::Transfer,
        Self::Impulse,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Project => "Project",
            Self::Inspector => "Inspector",
            Self::Magnitude => "Magnitude",
            Self::Phase => "Phase",
            Self::History => "Spectrograph",
            Self::Rta => "RTA",
            Self::Live => "Live",
            Self::Transfer => "Transfer",
            Self::Impulse => "Impulse",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Project => "project",
            Self::Inspector => "inspector",
            Self::Magnitude => "magnitude",
            Self::Phase => "phase",
            Self::History => "history",
            Self::Rta => "rta",
            Self::Live => "transport",
            Self::Transfer => "transfer",
            Self::Impulse => "impulse",
        }
    }
}

/// A tile's identity survives changing its view and moving it between splits.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(crate) struct TileId(pub usize);

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Tile {
    pub id: TileId,
    pub pane: Pane,
    pub range: f32,
    pub wrap: f32,
    pub banding: u8,
    pub impulse_duration: Option<u8>,
    pub coherence: Option<bool>,
}

impl Tile {
    fn new(id: TileId, pane: Pane) -> Self {
        Self {
            id,
            pane,
            range: 18.,
            wrap: 180.,
            banding: 12,
            impulse_duration: None,
            coherence: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn workspace(width: f32, height: f32) -> Self {
        Self {
            x: 0.,
            y: 0.,
            w: (width - 2. * GUTTER).max(0.),
            h: (height - TITLE_BAR_HEIGHT - FOOTER_HEIGHT).max(0.),
        }
    }

    fn split(self, axis: Axis, first: f32) -> (Self, Self, Self) {
        let span = axis.span(self);
        let gap = GUTTER.min(span);
        let first = first.clamp(0., span - gap);
        let part = |offset, size| match axis {
            Axis::X => Self {
                x: self.x + offset,
                w: size,
                ..self
            },
            Axis::Y => Self {
                y: self.y + offset,
                h: size,
                ..self
            },
        };
        (
            part(0., first),
            part(first, gap),
            part(first + gap, (span - (first + gap)).max(0.)),
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Axis {
    X,
    Y,
}

impl Axis {
    fn span(self, rect: Rect) -> f32 {
        match self {
            Self::X => rect.w,
            Self::Y => rect.h,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SplitId {
    Sidebar,
    Project,
    Controls,
    History,
    Response,
    Live,
    Transfer,
    Custom(usize),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Divider {
    pub id: SplitId,
    pub axis: Axis,
    pub rect: Rect,
    first: f32,
    span: f32,
    minimum: [f32; 2],
}

#[derive(Default)]
pub(crate) struct Geometry {
    pub panes: Vec<(Tile, Rect)>,
    pub dividers: Vec<Divider>,
}

#[derive(Clone, Copy)]
struct Viewport {
    width: f32,
    compact: bool,
    fold_history: bool,
}

#[derive(Clone)]
pub(crate) struct Layout {
    root: Node,
    next_id: usize,
    pub focused: Option<TileId>,
    pub maximized: Option<TileId>,
    pub fold_history: Option<bool>,
}

impl Layout {
    pub fn geometry(&self, workspace: Rect) -> Geometry {
        let mut geometry = Geometry::default();
        if let Some(pane) = self.maximized.and_then(|id| self.tile(id)) {
            geometry.panes.push((pane, workspace));
        } else {
            let height = workspace.h + TITLE_BAR_HEIGHT + FOOTER_HEIGHT;
            let viewport = Viewport {
                width: workspace.w + 2. * GUTTER,
                compact: height <= crate::metrics::COMPACT_HEIGHT,
                fold_history: self
                    .fold_history
                    .unwrap_or(height <= crate::metrics::FOLDED_HISTORY_HEIGHT),
            };
            self.root.arrange(viewport, workspace, &mut geometry);
        }
        geometry
    }

    pub fn can_fold_history(&self, id: TileId) -> bool {
        self.maximized.is_none() && self.root.history_strip() == Some(id)
    }

    pub fn toggle_maximize(&mut self, id: TileId) {
        self.focused = Some(id);
        self.maximized = self.maximized.is_none().then_some(id);
    }

    pub fn tile(&self, id: TileId) -> Option<Tile> {
        self.root.tile(id).copied()
    }

    pub fn active(&self) -> Option<Tile> {
        self.focused.and_then(|id| self.tile(id))
    }

    pub fn edit_tile(&mut self, id: TileId, edit: impl FnOnce(&mut Tile)) {
        if let Some(Node::Leaf(tile)) = self.root.leaf_mut(id) {
            edit(tile);
        }
    }

    pub fn change_view(&mut self, id: TileId, pane: Pane) {
        self.edit_tile(id, |tile| *tile = Tile::new(id, pane));
        self.focused = Some(id);
    }

    pub fn close(&mut self, id: TileId) {
        self.maximized = None;
        self.root.remove(id);
        self.focused = self.root.first();
    }

    pub fn add(&mut self, pane: Pane) {
        let id = self.new_id();
        self.root = Node::Leaf(Tile::new(id, pane));
        self.focused = Some(id);
    }

    fn new_id(&mut self) -> TileId {
        let id = TileId(self.next_id);
        self.next_id += 1;
        id
    }

    pub fn snapshot(&self, compact: bool) -> Self {
        let mut layout = self.clone();
        layout.maximized = None;
        layout.fold_history.get_or_insert(compact);
        layout.root.remember_sizes();
        layout
    }

    pub fn resize(&mut self, divider: Divider, delta: f32) {
        if divider.span > 0. {
            let first = constrained(divider.first + delta, divider.span, divider.minimum);
            self.root.set_ratio(divider.id, Some(first / divider.span));
        }
    }

    pub fn reset_divider(&mut self, id: SplitId) {
        self.root.set_ratio(id, None);
    }
}

fn constrained(first: f32, span: f32, [a, b]: [f32; 2]) -> f32 {
    let available = (span - GUTTER).max(0.);
    if available < a + b {
        // An undersized host cannot satisfy both minima.
        available * a / (a + b)
    } else {
        first.clamp(a, available - b)
    }
}

#[derive(Clone)]
enum Node {
    Empty,
    Leaf(Tile),
    Split(Box<Split>),
}

#[derive(Clone)]
struct Split {
    id: SplitId,
    axis: Axis,
    minimum: [f32; 2],
    default_size: fn(Viewport, Rect) -> f32,
    initial_ratio: Option<f32>,
    ratio: Option<f32>,
    children: [Node; 2],
}

impl Node {
    fn first(&self) -> Option<TileId> {
        match self {
            Self::Empty => None,
            Self::Leaf(tile) => Some(tile.id),
            Self::Split(split) => split.children[0].first(),
        }
    }

    fn tile(&self, id: TileId) -> Option<&Tile> {
        match self {
            Self::Leaf(tile) if tile.id == id => Some(tile),
            Self::Split(split) => split.children.iter().find_map(|child| child.tile(id)),
            _ => None,
        }
    }

    fn leaf_mut(&mut self, id: TileId) -> Option<&mut Node> {
        match self {
            Self::Leaf(tile) if tile.id == id => Some(self),
            Self::Split(split) => split
                .children
                .iter_mut()
                .find_map(|child| child.leaf_mut(id)),
            _ => None,
        }
    }

    fn remove(&mut self, id: TileId) -> bool {
        match self {
            Self::Leaf(tile) if tile.id == id => *self = Self::Empty,
            Self::Split(split) => {
                let Some(i) = split.children.iter_mut().position(|node| node.remove(id)) else {
                    return false;
                };
                if matches!(split.children[i], Self::Empty) {
                    *self = std::mem::replace(&mut split.children[1 - i], Self::Empty);
                }
            }
            _ => return false,
        }
        true
    }

    // A copy's divider reset returns to the position at duplication.
    fn remember_sizes(&mut self) {
        if let Self::Split(split) = self {
            split.initial_ratio = split.ratio;
            for child in &mut split.children {
                child.remember_sizes();
            }
        }
    }

    fn set_ratio(&mut self, id: SplitId, ratio: Option<f32>) {
        if let Self::Split(split) = self {
            if split.id == id {
                split.ratio = ratio.or(split.initial_ratio);
            } else {
                for child in &mut split.children {
                    child.set_ratio(id, ratio);
                }
            }
        }
    }

    fn history_strip(&self) -> Option<TileId> {
        let Self::Split(split) = self else {
            return None;
        };
        split
            .history_strip()
            .or_else(|| split.children.iter().find_map(Self::history_strip))
    }

    fn arrange(&self, viewport: Viewport, bounds: Rect, out: &mut Geometry) {
        match self {
            Self::Empty => (),
            Self::Leaf(pane) => out.panes.push((*pane, bounds)),
            Self::Split(split) => {
                let span = split.axis.span(bounds);
                let strip = viewport.fold_history && split.history_strip().is_some();
                let first = if strip {
                    span - GUTTER - 45.
                } else {
                    split.first_size(viewport, bounds)
                };
                let (a, rect, b) = bounds.split(split.axis, first);
                if !strip {
                    out.dividers.push(Divider {
                        id: split.id,
                        axis: split.axis,
                        rect,
                        first: split.axis.span(a),
                        span,
                        minimum: split.minimum,
                    });
                }
                split.children[0].arrange(viewport, a, out);
                split.children[1].arrange(viewport, b, out);
            }
        }
    }
}

impl Split {
    fn first_size(&self, viewport: Viewport, bounds: Rect) -> f32 {
        let span = self.axis.span(bounds);
        let mut minimum = self.minimum;
        let first = match self.ratio {
            Some(ratio) => ratio * span,
            None => {
                let default = (self.default_size)(viewport, bounds);
                // The prototype's compact Live preset is 111 px, one below its drag minimum.
                if self.id == SplitId::Live {
                    minimum[0] = minimum[0].min(default);
                }
                default
            }
        };
        constrained(first, span, minimum)
    }

    fn history_strip(&self) -> Option<TileId> {
        match (self.id, &self.children[1]) {
            (SplitId::History, Node::Leaf(t)) if t.pane == Pane::History => Some(t.id),
            _ => None,
        }
    }
}

pub(crate) mod docking;
mod presets;
#[cfg(test)]
mod tests;
