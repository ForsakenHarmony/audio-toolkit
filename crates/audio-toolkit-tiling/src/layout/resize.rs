//! Dragging moves a single boundary. The panes touching that boundary
//! absorb the change, even when they are nested several splits deep.
use super::{Axis, Divider, Layout, Node, Pane, Rect, SplitSize, Viewport, GUTTER};

impl<P: Pane> Layout<P> {
    /// Delta is measured from the supplied divider geometry.
    pub fn resize(&mut self, divider: Divider, delta: f32) -> bool {
        // An undersized layout can already violate one or both minima.
        // Never force an existing edge to jump to a minimum on pointer down.
        let [a, b] = divider.minimum;
        let first = (divider.first + delta).clamp(
            a.min(divider.first),
            (divider.span - GUTTER - b).max(divider.first),
        );
        self.move_divider(divider, Some(first))
    }

    /// Restore the default position as far as the adjacent panes allow.
    pub fn reset_divider(&mut self, divider: Divider) -> bool {
        self.move_divider(divider, None)
    }

    fn move_divider(&mut self, divider: Divider, target: Option<f32>) -> bool {
        let Some(split) = self.root.split_mut(divider.id) else {
            return false;
        };
        let Divider {
            viewport,
            axis,
            bounds,
            span,
            ..
        } = divider;
        if span <= 0. || split.folded_strip(viewport).is_some() {
            return false;
        }
        let (a, _, b) = split.parts(viewport, bounds);
        let current = axis.span(a);
        let desired =
            target.unwrap_or_else(|| split.first_size(viewport, bounds, split.initial_size));
        let [before, after] = &mut split.children;
        let first = if desired < current {
            desired.max(current - before.shrink_room(viewport, a, axis, Edge::End))
        } else {
            desired.min(current + after.shrink_room(viewport, b, axis, Edge::Start))
        };
        let reset = target.is_none() && first == desired;
        if first == current {
            if reset && split.size != split.initial_size {
                split.size = split.initial_size;
                return true;
            }
            return false;
        }
        let (new_a, _, new_b) = bounds.split(axis, first);
        before.pin_dividers(viewport, a, new_a);
        after.pin_dividers(viewport, b, new_b);
        split.size = if reset {
            split.initial_size
        } else {
            SplitSize::Measured { first, span }
        };
        true
    }
}

#[derive(Clone, Copy)]
enum Edge {
    Start,
    End,
}

impl<P: Pane> Node<P> {
    // At a parallel split only one child touches the moving edge. At a
    // perpendicular split both do, so the tighter constraint wins.
    fn shrink_room(&self, viewport: Viewport, bounds: Rect, axis: Axis, edge: Edge) -> f32 {
        let Self::Split(split) = self else {
            return axis.span(bounds);
        };
        let (a, _, b) = split.parts(viewport, bounds);
        let [before, after] = &split.children;
        if split.axis != axis {
            return before
                .shrink_room(viewport, a, axis, edge)
                .min(after.shrink_room(viewport, b, axis, edge));
        }
        // A folded strip has no draggable divider. It keeps its size and
        // the remaining pane absorbs the change from either direction.
        let limits = split.minimum_for(bounds);
        let (child, region, minimum) = match edge {
            Edge::End if split.folded_strip(viewport).is_none() => (after, b, limits[1]),
            _ => (before, a, limits[0]),
        };
        (axis.span(region) - minimum)
            .max(0.)
            .min(child.shrink_room(viewport, region, axis, edge))
    }

    // Re-express a stationary divider in its new parent coordinates. Leave
    // responsive defaults alone when they already give the right position.
    fn pin_dividers(&mut self, viewport: Viewport, old: Rect, new: Rect) {
        if old == new {
            return;
        }
        let Self::Split(split) = self else { return };
        let (a, divider, b) = split.parts(viewport, old);
        let axis = split.axis;
        let span = axis.span(new);
        let position = axis.origin(divider);
        let stays_fixed =
            |size| axis.origin(new) + split.first_size(viewport, new, size) == position;
        if span > GUTTER && split.folded_strip(viewport).is_none() && !stays_fixed(split.size) {
            split.size = if stays_fixed(split.initial_size) {
                split.initial_size
            } else {
                SplitSize::Measured {
                    first: position - axis.origin(new),
                    span,
                }
            };
        }
        let (new_a, _, new_b) = split.parts(viewport, new);
        split.children[0].pin_dividers(viewport, a, new_a);
        split.children[1].pin_dividers(viewport, b, new_b);
    }
}
