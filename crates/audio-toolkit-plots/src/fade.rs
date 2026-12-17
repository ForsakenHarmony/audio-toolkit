use super::Plot;
use audio_toolkit_ui::theme;
use gpui::{fill, linear_color_stop, linear_gradient, rgb, rgba, Window};

impl Plot {
    pub(super) fn fade_grid(&self, window: &mut Window, inset: f32) {
        // Soften the grid separately before drawing the response over it.
        for edge in [Edge::Left, Edge::Right] {
            self.shade(window, edge, 0., inset, 1., 0.);
        }
        let start = 46f32.min(self.height * 0.5);
        self.shade(window, Edge::Top, 0., start * 0.4, 1., 1.);
        self.shade(window, Edge::Top, start * 0.4, start, 1., 0.);
        self.shade(
            window,
            Edge::Bottom,
            0.,
            32f32.min(self.height * 0.4),
            1.,
            0.,
        );
    }

    pub(super) fn fade(&self, window: &mut Window, edge: Edge, inset: f32, reach: f32) {
        // The prototype's three-stop alpha mask, painted in the underlying tile color.
        let knee = inset + 0.3 * (reach - inset);
        self.shade(window, edge, 0., inset, 1., 1.);
        self.shade(window, edge, inset, knee, 1., 0.867);
        self.shade(window, edge, knee, reach, 0.867, 0.);
    }

    fn shade(&self, window: &mut Window, edge: Edge, from: f32, to: f32, a: f32, b: f32) {
        let length = to - from;
        if length <= 0. {
            return;
        }
        let (rect, angle) = match edge {
            Edge::Left => (self.rect(from, 0., length, self.height), 90.),
            Edge::Right => (self.rect(self.width - to, 0., length, self.height), 270.),
            Edge::Top => (self.rect(0., from, self.width, length), 180.),
            Edge::Bottom => (self.rect(0., self.height - to, self.width, length), 0.),
        };
        if a == 1. && b == 1. {
            window.paint_quad(fill(rect, rgb(theme::BG)));
            return;
        }
        let stop = |alpha: f32, position| {
            linear_color_stop(
                rgba((theme::BG << 8) | (alpha * 255.).round() as u32),
                position,
            )
        };
        window.paint_quad(fill(rect, linear_gradient(angle, stop(a, 0.), stop(b, 1.))));
    }
}

#[derive(Clone, Copy)]
pub(super) enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}
