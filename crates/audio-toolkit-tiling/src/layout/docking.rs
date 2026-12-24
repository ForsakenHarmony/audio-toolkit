//! Candidates are actual layouts. The preview and drop therefore use identical geometry.
use super::{
    Axis, Divider, Geometry, Layout, Node, Pane, Rect, Split, SplitId, SplitSize, Tile, TileId,
    Viewport, GUTTER,
};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Top,
    Right,
    Bottom,
}
impl Side {
    const ALL: [Self; 4] = [Self::Left, Self::Top, Self::Right, Self::Bottom];
    pub fn axis(self) -> Axis {
        match self {
            Self::Left | Self::Right => Axis::X,
            _ => Axis::Y,
        }
    }
    pub fn before(self) -> bool {
        matches!(self, Self::Left | Self::Top)
    }
    fn offset(self) -> (f32, f32) {
        match self {
            Self::Left => (-1., 0.),
            Self::Right => (1., 0.),
            Self::Top => (0., -1.),
            Self::Bottom => (0., 1.),
        }
    }
}

impl<P: Pane> Layout<P> {
    /// Compare tile order and axis changes independently of divider sizes
    /// and equivalent nesting along a single axis.
    pub fn arrangement(&self) -> impl Eq + std::hash::Hash {
        self.root.arrangement()
    }

    fn split(&mut self, target: Option<TileId>, tile: Tile<P>, side: Side) {
        let id = SplitId::Custom(self.new_id().0);
        let node = match target {
            Some(id) => self.root.leaf_mut(id).expect("existing destination tile"),
            None => &mut self.root,
        };
        let old = std::mem::replace(node, Node::Empty);
        let fraction = if target.is_some() { 0.5 } else { 0.26 };
        *node = if matches!(old, Node::Empty) {
            Node::Leaf(tile)
        } else if side.before() {
            branch(id, side.axis(), fraction, [Node::Leaf(tile), old])
        } else {
            branch(id, side.axis(), 1. - fraction, [old, Node::Leaf(tile)])
        };
    }

    /// Duplicate the current settings of a tile that still exists.
    pub fn duplicate(&mut self, original: TileId, side: Side) -> bool {
        let Some(mut tile) = self.tile(original) else {
            return false;
        };
        tile.id = self.new_id();
        self.split(Some(original), tile, side);
        self.focused = Some(tile.id);
        self.maximized = None;
        true
    }

    // Insert between both subtrees of a split, keeping their relative proportions.
    fn insert(&mut self, edge: Divider, tile: Tile<P>) {
        let length = (edge.span - GUTTER).max(1.);
        let cap = if edge.axis == Axis::X { 310. } else { 235. };
        let span = (length / 3.)
            .min(edge.first)
            .min(length - edge.first)
            .min(cap);
        let first = (length - span - GUTTER).max(0.) * edge.first / length;
        let ratio = span / (length - first).max(1.);
        let id = SplitId::Custom(self.new_id().0);
        let node = self.root.split_mut(edge.id).expect("existing divider");
        let b = std::mem::replace(&mut node.children[1], Node::Empty);
        node.children[1] = branch(id, edge.axis, ratio, [Node::Leaf(tile), b]);
        let min = minimum(edge.axis);
        node.minimum = [min, 2. * min + GUTTER];
        node.compact_minimum = None;
        node.size = SplitSize::Ratio(first / edge.span.max(1.));
        node.initial_size = node.size;
    }
}

fn minimum(axis: Axis) -> f32 {
    if axis == Axis::X {
        152.
    } else {
        68.
    }
}

fn branch<P: Pane>(id: SplitId, axis: Axis, fraction: f32, children: [Node<P>; 2]) -> Node<P> {
    Node::Split(Box::new(Split {
        id,
        axis,
        children,
        minimum: [minimum(axis); 2],
        size: SplitSize::Ratio(fraction),
        initial_size: SplitSize::Ratio(0.5),
        fold: None,
        compact_minimum: None,
        default_size: match axis {
            Axis::X => |_, bounds| bounds.w / 2.,
            Axis::Y => |_, bounds| bounds.h / 2.,
        },
    }))
}

impl<P: Pane> Node<P> {
    // A | (B | C) and (A | B) | C give the same destination. Ignore sizing
    // and same-axis nesting, but retain each change of axis and each tile ID.
    fn arrangement(&self) -> String {
        fn visit<P: Pane>(node: &Node<P>, parent: Option<Axis>, out: &mut String) {
            match node {
                Node::Empty => (),
                Node::Leaf(t) => {
                    out.push_str(&t.id.0.to_string());
                    out.push(',');
                }
                Node::Split(s) => {
                    let nested = Some(s.axis) != parent;
                    if nested {
                        out.push(if s.axis == Axis::X { '[' } else { '(' });
                    }
                    for child in &s.children {
                        visit(child, Some(s.axis), out);
                    }
                    if nested {
                        out.push(if s.axis == Axis::X { ']' } else { ')' });
                    }
                }
            }
        }
        let mut out = String::new();
        visit(self, None, &mut out);
        out
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Kind {
    Outer(Side),
    Shared(Axis, Rect),
    Compass(Side),
}

pub struct Target<P: Pane> {
    pub kind: Kind,
    pub rect: Rect,
    pub result: Layout<P>,
}

pub struct Targets<P: Pane> {
    pub(crate) viewport: Viewport,
    original: Geometry<P>,
    base: Layout<P>,
    moving: Tile<P>,
    reserved: HashSet<String>,
    rails: Vec<Target<P>>,
    outer: Vec<Target<P>>,
    local: Vec<Target<P>>,
    hovered: Option<TileId>,
    pub selected: Option<usize>,
}

impl Rect {
    fn contains(self, x: f32, y: f32, padding: f32) -> bool {
        x >= self.x - padding
            && x <= self.x + self.w + padding
            && y >= self.y - padding
            && y <= self.y + self.h + padding
    }

    fn centered(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self {
            x: x - w / 2.,
            y: y - h / 2.,
            w,
            h,
        }
    }
    fn rail(self, axis: Axis) -> Self {
        let (w, h) = match axis {
            Axis::X => (26., (self.h * 0.55).min(56.)),
            Axis::Y => ((self.w * 0.55).min(56.), 26.),
        };
        Self::centered(self.x + self.w / 2., self.y + self.h / 2., w, h)
    }
}

impl<P: Pane> Targets<P> {
    /// Resolve the source from the current layout so a stale drag cannot
    /// bring back a closed tile or overwrite its settings.
    pub fn for_tile(
        layout: &Layout<P>,
        id: TileId,
        copy: bool,
        viewport: Viewport,
    ) -> Option<Self> {
        if !copy && !layout.has_multiple_tiles() {
            return None;
        }
        let mut moving = layout.tile(id)?;
        let workspace = viewport.bounds();
        let original = layout.geometry(viewport);
        let mut base = layout.clone();
        if copy {
            moving.id = base.new_id();
        } else {
            base.root.remove(moving.id);
        }
        base.focused = Some(moving.id);
        let mut reserved = HashSet::from([layout.root.arrangement()]);
        let mut outer = Vec::new();
        let mut rails = Vec::new();
        for side in Side::ALL {
            let mut result = base.clone();
            result.split(None, moving, side);
            reserved.insert(result.root.arrangement());
            let (dx, dy) = side.offset();
            let (x, y) = (workspace.w / 2., workspace.h / 2.);
            let rect = Rect::centered(
                x + dx * (x - 9.),
                y + dy * (y - 9.),
                if dx == 0. { 76. } else { 14. },
                if dy == 0. { 76. } else { 14. },
            );
            outer.push(Target {
                kind: Kind::Outer(side),
                rect,
                result,
            });
        }
        // Position rails on the visible split, but compute insertions on the tree
        // after removing the source. Its immediate parent no longer exists there.
        let remaining = base.geometry(viewport);
        for edge in &original.dividers {
            let Some(&divider) = remaining.dividers.iter().find(|d| d.id == edge.id) else {
                continue;
            };
            let mut result = base.clone();
            result.insert(divider, moving);
            if reserved.insert(result.root.arrangement()) {
                rails.push(Target {
                    kind: Kind::Shared(edge.axis, edge.rect),
                    rect: edge.rect.rail(edge.axis),
                    result,
                });
            }
        }
        Some(Self {
            viewport,
            original,
            base,
            moving,
            reserved,
            outer,
            rails,
            local: Vec::new(),
            hovered: None,
            selected: None,
        })
    }

    fn hover(&mut self, hover: Option<(Tile<P>, Rect)>) {
        let id = hover.map(|(tile, _)| tile.id);
        if id == self.hovered {
            return;
        }
        self.hovered = id;
        self.local.clear();
        let Some((tile, rect)) = hover else { return };
        for rail in &self.rails {
            let Kind::Shared(axis, edge) = rail.kind else {
                continue;
            };
            // A divider touches a tile if its extent covers that tile's side.
            let touches = match axis {
                Axis::X => {
                    edge.y <= rect.y + 0.01
                        && edge.y + edge.h >= rect.y + rect.h - 0.01
                        && ((edge.x - rect.x - rect.w).abs() < 0.01
                            || (edge.x + edge.w - rect.x).abs() < 0.01)
                }
                Axis::Y => {
                    edge.x <= rect.x + 0.01
                        && edge.x + edge.w >= rect.x + rect.w - 0.01
                        && ((edge.y - rect.y - rect.h).abs() < 0.01
                            || (edge.y + edge.h - rect.y).abs() < 0.01)
                }
            };
            if touches {
                self.local.push(Target {
                    kind: rail.kind,
                    rect: rail.rect,
                    result: rail.result.clone(),
                });
            }
        }
        if tile.id == self.moving.id {
            return;
        }
        let size = ((rect.h.min(rect.w) - 12.) / 3.).floor().clamp(10., 34.);
        for side in Side::ALL {
            let mut result = self.base.clone();
            result.split(Some(tile.id), self.moving, side);
            if self.reserved.contains(&result.root.arrangement()) {
                continue;
            }
            let (dx, dy) = side.offset();
            let rect = Rect::centered(
                rect.x + rect.w / 2. + dx * (size + 4.),
                rect.y + rect.h / 2. + dy * (size + 4.),
                size,
                size,
            );
            self.local.push(Target {
                kind: Kind::Compass(side),
                rect,
                result,
            });
        }
    }

    pub fn compass_center(&self) -> Option<(f32, f32)> {
        let id = self.hovered?;
        let (_, rect) = self.original.panes.iter().find(|(t, _)| t.id == id)?;
        Some((rect.x + rect.w / 2., rect.y + rect.h / 2.))
    }

    pub fn iter(&self) -> impl Iterator<Item = &Target<P>> {
        self.outer.iter().chain(&self.local)
    }
    pub fn choice(&self) -> Option<&Target<P>> {
        self.iter().nth(self.selected?)
    }
    pub fn preview(&self) -> Option<Rect> {
        self.choice()?
            .result
            .geometry(self.viewport)
            .panes
            .into_iter()
            .find(|(t, _)| t.id == self.moving.id)
            .map(|(_, r)| r)
    }

    pub fn update(&mut self, x: f32, y: f32) {
        let w = self.viewport.bounds();
        let hit = |t: &Target<P>| t.rect.contains(x, y, 2.);
        let edges = [x, y, w.w - x, w.h - y];
        let nearest = (0..4)
            .min_by(|&a, &b| edges[a].total_cmp(&edges[b]))
            .unwrap();
        if edges[nearest] >= 17. {
            if let Some(i) = self
                .local
                .iter()
                .position(|t| matches!(t.kind, Kind::Shared(..)) && hit(t))
            {
                self.selected = Some(self.outer.len() + i);
                return;
            }
        }
        let hovered = self
            .original
            .panes
            .iter()
            .copied()
            .find(|(_, r)| r.contains(x, y, GUTTER / 2.));
        self.hover(hovered);
        self.selected = if !w.contains(x, y, 0.) {
            None
        } else if edges[nearest] < 17. {
            Some(nearest)
        } else {
            self.local
                .iter()
                .position(hit)
                .map(|i| self.outer.len() + i)
        };
    }
}
