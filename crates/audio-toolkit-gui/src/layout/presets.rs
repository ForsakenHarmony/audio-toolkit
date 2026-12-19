//! Presets share responsive branches until the user moves a divider.
use super::{Axis, Layout, Node, Pane, Rect, Split, SplitId, Tile, TileId, Viewport};
use Axis::{X, Y};
use Pane::*;

fn split(
    id: SplitId,
    axis: Axis,
    minimum: [f32; 2],
    default_size: fn(Viewport, Rect) -> f32,
    children: [Node; 2],
) -> Node {
    Node::Split(Box::new(Split {
        id,
        axis,
        minimum,
        default_size,
        initial_ratio: None,
        ratio: None,
        children,
    }))
}

fn leaf(pane: Pane) -> Node {
    Node::Leaf(Tile::new(TileId(pane as usize), pane))
}

fn sidebar(main: Node) -> Node {
    let sidebar = split(
        SplitId::Project,
        Y,
        [170., 135.],
        |viewport, bounds| (bounds.h - if viewport.compact { 299. } else { 314. }).min(390.),
        [leaf(Project), leaf(Inspector)],
    );
    split(
        SplitId::Sidebar,
        X,
        [196., 610.],
        |viewport, _| (viewport.width * 0.18).clamp(224., 290.),
        [sidebar, main],
    )
}

fn response() -> Node {
    split(
        SplitId::Response,
        Y,
        [140., 124.],
        |_, bounds| bounds.h * 0.55,
        [leaf(Magnitude), leaf(Phase)],
    )
}

fn stack(top: Node, bottom: Pane, size: fn(Viewport, Rect) -> f32) -> Node {
    split(SplitId::History, Y, [268., 90.], size, [top, leaf(bottom)])
}

fn controls(center: Node, lower: Pane) -> Node {
    let bottom = split(
        SplitId::Transfer,
        Y,
        [128., 105.],
        |viewport, _| if viewport.compact { 275. } else { 293. },
        [leaf(Transfer), leaf(lower)],
    );
    let controls = split(
        SplitId::Live,
        Y,
        [112., 332.],
        |viewport, _| if viewport.compact { 111. } else { 117. },
        [leaf(Live), bottom],
    );
    split(
        SplitId::Controls,
        X,
        [350., 204.],
        |viewport, bounds| bounds.w - (viewport.width * 0.2).clamp(249., 310.),
        [center, controls],
    )
}

impl Layout {
    fn preset(root: Node, focused: Pane) -> Self {
        Self {
            root,
            next_id: Pane::ALL.len(),
            focused: Some(TileId(focused as usize)),
            maximized: None,
            fold_history: Some(false),
        }
    }

    pub fn transfer() -> Self {
        Self::preset(controls(response(), Impulse), Magnitude)
    }

    pub fn impulse() -> Self {
        let center = stack(leaf(Impulse), Magnitude, |_, bounds| bounds.h * 0.60);
        Self::preset(sidebar(center), Impulse)
    }

    pub fn spectrum() -> Self {
        let center = stack(leaf(Rta), History, |_, bounds| bounds.h * 0.47);
        Self::preset(controls(center, Project), Rta)
    }
}

impl Default for Layout {
    fn default() -> Self {
        let center = stack(response(), History, |_, bounds| bounds.h * 0.68);
        Self {
            fold_history: None,
            ..Self::preset(sidebar(controls(center, Impulse)), Magnitude)
        }
    }
}
