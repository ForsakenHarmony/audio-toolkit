use crate::{Pane, GUTTER};

/// A tile's identity survives changing its view and moving it between splits.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct TileId(pub usize);

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tile<P: Pane> {
    pub id: TileId,
    pub pane: P,
    pub settings: P::Settings,
}

impl<P: Pane> Tile<P> {
    fn new(id: TileId, pane: P) -> Self {
        Self {
            id,
            pane,
            settings: P::Settings::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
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
pub enum Axis {
    X,
    Y,
}

impl Axis {
    fn origin(self, rect: Rect) -> f32 {
        match self {
            Self::X => rect.x,
            Self::Y => rect.y,
        }
    }

    fn span(self, rect: Rect) -> f32 {
        match self {
            Self::X => rect.w,
            Self::Y => rect.h,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SplitId {
    Named(&'static str),
    Custom(usize),
}

#[derive(Clone, Copy, Debug)]
pub struct Divider {
    pub id: SplitId,
    pub axis: Axis,
    pub rect: Rect,
    pub first: f32,
    pub span: f32,
    pub minimum: [f32; 2],
    bounds: Rect,
    viewport: Viewport,
}

pub struct Geometry<P: Pane> {
    pub panes: Vec<(Tile<P>, Rect)>,
    pub dividers: Vec<Divider>,
}

/// Window dimensions and space occupied above and below the tiling surface.
/// All tile and divider rectangles are relative to the surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub width: f32,
    pub height: f32,
    pub top: f32,
    pub bottom: f32,
}

impl Viewport {
    pub fn bounds(self) -> Rect {
        Rect {
            x: 0.,
            y: 0.,
            w: (self.width - 2. * GUTTER).max(0.),
            h: (self.height - self.top - self.bottom).max(0.),
        }
    }
}

#[derive(Clone)]
pub struct Layout<P: Pane> {
    root: Node<P>,
    next_id: usize,
    pub(crate) focused: Option<TileId>,
    pub(crate) maximized: Option<TileId>,
}

impl<P: Pane> Layout<P> {
    /// Preset tile IDs and split names must each be unique within the tree.
    pub fn new(preset: Preset<P>, focused: TileId) -> Self {
        let root = preset.0;
        let mut ids = std::collections::HashSet::new();
        root.validate(&mut ids, &mut std::collections::HashSet::new());
        assert!(ids.contains(&focused), "missing initial focus");
        Self {
            next_id: ids.iter().map(|id| id.0).max().unwrap() + 1,
            root,
            focused: Some(focused),
            maximized: None,
        }
    }

    pub fn focused(&self) -> Option<TileId> {
        self.focused
    }

    pub fn maximized(&self) -> Option<TileId> {
        self.maximized
    }

    pub fn geometry(&self, viewport: Viewport) -> Geometry<P> {
        let mut geometry = Geometry {
            panes: Vec::new(),
            dividers: Vec::new(),
        };
        let workspace = viewport.bounds();
        if let Some(pane) = self.maximized.and_then(|id| self.tile(id)) {
            geometry.panes.push((pane, workspace));
        } else {
            self.root.arrange(viewport, workspace, &mut geometry);
        }
        geometry
    }

    pub fn can_fold(&self, id: TileId) -> bool {
        self.maximized.is_none() && self.root.fold(id).is_some()
    }

    pub fn set_folded(&mut self, id: TileId, folded: bool) -> bool {
        if let Some(fold) = self
            .root
            .fold(id)
            .and_then(|split| self.root.split_mut(split))
            .and_then(|split| split.fold.as_mut())
        {
            return fold.folded.replace(folded) != Some(folded);
        }
        false
    }

    pub fn has_multiple_tiles(&self) -> bool {
        matches!(self.root, Node::Split(_))
    }

    pub fn toggle_maximize(&mut self, id: TileId) {
        if !self.has_multiple_tiles() || self.tile(id).is_none() {
            return;
        }
        self.focused = Some(id);
        self.maximized = self.maximized.is_none().then_some(id);
    }

    pub fn tile(&self, id: TileId) -> Option<Tile<P>> {
        self.root.tile(id).copied()
    }

    pub fn active(&self) -> Option<Tile<P>> {
        self.focused.and_then(|id| self.tile(id))
    }

    pub(crate) fn edit_tile(&mut self, id: TileId, edit: impl FnOnce(&mut Tile<P>)) {
        if let Some(Node::Leaf(tile)) = self.root.leaf_mut(id) {
            edit(tile);
        }
    }

    pub fn change_view(&mut self, id: TileId, pane: P) -> bool {
        let Some(Node::Leaf(tile)) = self.root.leaf_mut(id) else {
            return false;
        };
        if tile.pane == pane {
            return false;
        }
        *tile = Tile::new(id, pane);
        self.focused = Some(id);
        true
    }

    pub fn close(&mut self, id: TileId) -> bool {
        if !self.root.remove(id) {
            return false;
        }
        self.maximized = None;
        self.focused = self.root.first();
        true
    }

    /// Populate an empty layout. Existing panes are left untouched.
    pub fn add_to_empty(&mut self, pane: P) -> bool {
        if !matches!(self.root, Node::Empty) {
            return false;
        }
        let id = self.new_id();
        self.root = Node::Leaf(Tile::new(id, pane));
        self.focused = Some(id);
        true
    }

    fn new_id(&mut self) -> TileId {
        let id = TileId(self.next_id);
        self.next_id += 1;
        id
    }

    /// Use the current divider positions and fold state as the copy's
    /// reset defaults. The height is the full window height in logical pixels.
    pub fn snapshot(&self, height: f32) -> Self {
        let mut layout = self.clone();
        layout.maximized = None;
        layout.root.remember_sizes(height);
        layout
    }
}

fn constrained(first: f32, span: f32, [a, b]: [f32; 2]) -> f32 {
    let available = (span - GUTTER).max(0.);
    if available < a + b {
        // An undersized host cannot satisfy both minima.
        available * a / (a + b)
    } else {
        // At the exact threshold, subtracting b can round below a.
        first.clamp(a, (available - b).max(a))
    }
}

#[derive(Clone)]
enum Node<P: Pane> {
    Empty,
    Leaf(Tile<P>),
    Split(Box<Split<P>>),
}

#[derive(Clone, Copy, PartialEq)]
enum SplitSize {
    Default,
    Ratio(f32),
    // Keep an exact pixel position while dragging. On a window resize
    // use its proportion and reapply the constraints for the new span.
    Measured { first: f32, span: f32 },
}

#[derive(Clone)]
struct Split<P: Pane> {
    id: SplitId,
    axis: Axis,
    minimum: [f32; 2],
    default_size: fn(Viewport, Rect) -> f32,
    compact_minimum: Option<[f32; 2]>,
    fold: Option<Fold<P>>,
    initial_size: SplitSize,
    size: SplitSize,
    children: [Node<P>; 2],
}

impl<P: Pane> Node<P> {
    fn validate(
        &self,
        tiles: &mut std::collections::HashSet<TileId>,
        splits: &mut std::collections::HashSet<SplitId>,
    ) {
        match self {
            Self::Leaf(tile) => assert!(tiles.insert(tile.id), "duplicate tile ID"),
            Self::Split(split) => {
                assert!(splits.insert(split.id), "duplicate split name");
                for child in &split.children {
                    child.validate(tiles, splits);
                }
            }
            Self::Empty => unreachable!(),
        }
    }

    fn first(&self) -> Option<TileId> {
        match self {
            Self::Empty => None,
            Self::Leaf(tile) => Some(tile.id),
            Self::Split(split) => split.children[0].first(),
        }
    }

    fn tile(&self, id: TileId) -> Option<&Tile<P>> {
        match self {
            Self::Leaf(tile) if tile.id == id => Some(tile),
            Self::Split(split) => split.children.iter().find_map(|child| child.tile(id)),
            _ => None,
        }
    }

    fn leaf_mut(&mut self, id: TileId) -> Option<&mut Node<P>> {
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
    fn remember_sizes(&mut self, height: f32) {
        if let Self::Split(split) = self {
            split.initial_size = split.size;
            if let Some(fold) = &mut split.fold {
                fold.folded = Some(fold.is_folded(height));
            }
            for child in &mut split.children {
                child.remember_sizes(height);
            }
        }
    }

    fn split_mut(&mut self, id: SplitId) -> Option<&mut Split<P>> {
        let Self::Split(s) = self else { return None };
        if s.id == id {
            Some(s)
        } else {
            s.children.iter_mut().find_map(|n| n.split_mut(id))
        }
    }

    fn fold(&self, id: TileId) -> Option<SplitId> {
        let Self::Split(split) = self else {
            return None;
        };
        if split.foldable_tile() == Some(id) {
            Some(split.id)
        } else {
            split.children.iter().find_map(|child| child.fold(id))
        }
    }

    fn arrange(&self, viewport: Viewport, bounds: Rect, out: &mut Geometry<P>) {
        match self {
            Self::Empty => (),
            Self::Leaf(pane) => out.panes.push((*pane, bounds)),
            Self::Split(split) => {
                let (a, rect, b) = split.parts(viewport, bounds);
                if split.folded_strip(viewport).is_none() {
                    out.dividers.push(Divider {
                        id: split.id,
                        axis: split.axis,
                        rect,
                        first: split.axis.span(a),
                        span: split.axis.span(bounds),
                        bounds,
                        viewport,
                        minimum: split.minimum_for(bounds),
                    });
                }
                split.children[0].arrange(viewport, a, out);
                split.children[1].arrange(viewport, b, out);
            }
        }
    }
}

impl<P: Pane> Split<P> {
    fn folded_strip(&self, viewport: Viewport) -> Option<Fold<P>> {
        self.fold
            .filter(|fold| self.foldable_tile().is_some() && fold.is_folded(viewport.height))
    }

    fn parts(&self, viewport: Viewport, bounds: Rect) -> (Rect, Rect, Rect) {
        let first = if let Some(strip) = self.folded_strip(viewport) {
            self.axis.span(bounds) - GUTTER - strip.size
        } else {
            self.first_size(viewport, bounds, self.size)
        };
        bounds.split(self.axis, first)
    }

    // When the normal drag limits no longer fit, reserve each pane's
    // share of the compact layout until the trailing pane has enough room.
    fn minimum_for(&self, bounds: Rect) -> [f32; 2] {
        let Some([compact_first, compact_second]) = self.compact_minimum else {
            return self.minimum;
        };
        let available = self.axis.span(bounds) - GUTTER;
        let [first, second] = self.minimum;
        if available >= first + second {
            self.minimum
        } else {
            let share = available * compact_second / (compact_first + compact_second);
            [compact_first, share.clamp(compact_second, second)]
        }
    }

    fn first_size(&self, viewport: Viewport, bounds: Rect, size: SplitSize) -> f32 {
        let span = self.axis.span(bounds);
        let mut minimum = self.minimum_for(bounds);
        if let Some([compact_first, _]) = self.compact_minimum {
            // Keep the normal minimum for a split dragged at full size.
            // A smaller user-selected width remains valid as space returns.
            let preferred = match size {
                SplitSize::Measured { first, .. } => first.min(self.minimum[0]),
                _ => compact_first,
            };
            let room = span - GUTTER - minimum[1];
            minimum[0] = preferred.min(room).max(compact_first);
        }
        let first = match size {
            SplitSize::Measured {
                first,
                span: measured,
            } => {
                if span == measured {
                    return first;
                }
                (first / measured) * span
            }
            SplitSize::Ratio(ratio) => ratio * span,
            SplitSize::Default => (self.default_size)(viewport, bounds),
        };
        constrained(first, span, minimum)
    }

    fn foldable_tile(&self) -> Option<TileId> {
        match &self.children[1] {
            Node::Leaf(t) if t.pane == self.fold?.pane => Some(t.id),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
struct Fold<P> {
    pane: P,
    size: f32,
    threshold: Option<f32>,
    folded: Option<bool>,
}

impl<P> Fold<P> {
    fn is_folded(&self, height: f32) -> bool {
        self.folded
            .unwrap_or_else(|| self.threshold.is_some_and(|limit| height <= limit))
    }
}

/// A tree of panes with responsive split sizes, used to initialize a layout.
pub struct Preset<P: Pane>(Node<P>);

impl<P: Pane> Preset<P> {
    pub fn leaf(id: TileId, pane: P) -> Self {
        Self(Node::Leaf(Tile::new(id, pane)))
    }

    pub fn split(
        name: &'static str,
        axis: Axis,
        minimum: [f32; 2],
        default_size: fn(Viewport, Rect) -> f32,
        children: [Self; 2],
    ) -> Self {
        Self(Node::Split(Box::new(Split {
            id: SplitId::Named(name),
            axis,
            minimum,
            default_size,
            initial_size: SplitSize::Default,
            size: SplitSize::Default,
            fold: None,
            compact_minimum: None,
            children: children.map(|child| child.0),
        })))
    }

    /// Allow smaller panes when the normal drag limits cannot both fit.
    pub fn compact_minimum(mut self, minimum: [f32; 2]) -> Self {
        let Node::Split(split) = &mut self.0 else {
            panic!("expected a split")
        };
        split.compact_minimum = Some(minimum);
        self
    }

    /// Collapse the second child only while it directly contains this pane.
    /// An optional window height threshold enables automatic folding.
    pub fn foldable(mut self, pane: P, size: f32, threshold: Option<f32>) -> Self {
        let Node::Split(split) = &mut self.0 else {
            panic!("expected a split")
        };
        split.fold = Some(Fold {
            pane,
            size,
            threshold,
            folded: None,
        });
        self
    }
}

pub mod docking;
mod resize;
#[cfg(test)]
mod tests;
