use audio_toolkit_theme::{ui, with_alpha, THEME};
use std::{cell::Cell, rc::Rc};

use gpui::{
    canvas, div, fill, linear_color_stop, linear_gradient, point, prelude::*, px, relative, rgb,
    rgba, size, App, Bounds, CursorStyle, Entity, LineJoin, MouseButton, PathBuilder, PathStyle,
    Pixels, StrokeOptions, TextAlign, Window,
};

/// The sample function takes milliseconds relative to this trace's arrival.
pub struct ImpulseTrace {
    pub color: u32,
    pub arrival_ms: f32,
    pub delay_ms: f32,
    pub sample: Box<dyn Fn(f32) -> f32>,
}

/// Plot the primary response above an optional second trace.
#[derive(IntoElement)]
pub struct ImpulsePlot {
    pub primary: ImpulseTrace,
    pub secondary: Option<ImpulseTrace>,
    pub axis: ImpulseAxis,
    pub ticks_ms: Vec<f32>,
    /// Initial and double-click reset positions relative to the reference.
    pub window_ms: [f32; 2],
    pub width: f32,
}

// These offsets control only the visual window. Live frequency traces remain ungated.
struct TimeWindow {
    edges: [f32; 2],
    dragging: Option<usize>,
}

/// Times in milliseconds. In relative mode each trace uses its own delay as zero.
#[derive(Clone, Copy)]
pub struct ImpulseAxis {
    pub start: f32,
    pub span: f32,
    pub reference: f32,
    pub relative: bool,
}

impl ImpulseAxis {
    fn fraction(self, ms: f32) -> f32 {
        (ms - self.start) / self.span
    }

    fn peak(self, trace: &ImpulseTrace) -> f32 {
        if self.relative {
            trace.arrival_ms - trace.delay_ms
        } else {
            trace.arrival_ms
        }
    }
}

impl TimeWindow {
    fn move_to(&mut self, edge: usize, ms: f32, axis: ImpulseAxis) {
        let start = axis.start - axis.reference;
        let rounded = (ms * 100.).round() / 100.;
        self.edges[edge] = if edge == 0 {
            rounded.clamp(start.min(self.edges[0]), self.edges[1] - 0.25)
        } else {
            rounded.clamp(self.edges[0] + 0.25, (start + axis.span).max(self.edges[1]))
        };
    }
}

impl RenderOnce for ImpulsePlot {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_state(cx, |_, _| TimeWindow {
            edges: self.window_ms,
            dragging: None,
        });
        let edges = state.read(cx).edges;
        let axis = self.axis;
        let defaults = self.window_ms;
        let margin = 6. / self.width.max(12.);
        let bounds = Rc::new(Cell::new(Bounds::default()));
        let frame = bounds.clone();
        let drag = state.clone();
        let release = state.clone();
        let outside = state.clone();
        let plot =
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .child(
                    canvas(
                        move |rect, _, _| frame.set(rect),
                        move |rect, _, window, cx| draw(&self, edges, rect, window, cx),
                    )
                    .size_full(),
                )
                .children(edges.into_iter().enumerate().map(|(index, ms)| {
                    handle(state.clone(), index, ms, defaults[index], axis, margin)
                }))
                .on_mouse_move(move |event, window, cx| {
                    if let Some(edge) = drag.read(cx).dragging.filter(|_| event.dragging()) {
                        let rect = bounds.get();
                        let margin = (px(6.) * audio_toolkit_theme::interface_scale(window))
                            .min(rect.size.width / 2.);
                        let dx = (event.position.x - rect.origin.x)
                            .clamp(margin, rect.size.width - margin);
                        let t = dx / rect.size.width;
                        drag.update(cx, |s, cx| {
                            s.move_to(edge, axis.start - axis.reference + axis.span * t, axis);
                            cx.notify();
                        });
                    }
                })
                .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                    release.update(cx, |s, _| s.dragging = None)
                })
                .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                    outside.update(cx, |s, _| s.dragging = None)
                });
        let [left, right] = edges;
        let caption =
            format!("Window {left:+.2} → {right:+.2} ms ({:.2})", right - left).replace('-', "−");
        div().flex().flex_col().size_full().child(plot).child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .h(ui(15.))
                .mb(ui(5.))
                .px(ui(8.))
                .text_size(ui(THEME.font.caption))
                .text_color(rgb(THEME.colors.caption))
                .child(caption),
        )
    }
}

fn handle(
    state: Entity<TimeWindow>,
    index: usize,
    ms: f32,
    reset_ms: f32,
    axis: ImpulseAxis,
    margin: f32,
) -> impl IntoElement {
    let keys = state.clone();
    div()
        .id(("impulse-edge", index))
        .focusable()
        .tab_stop(true)
        .role(gpui::Role::Slider)
        .aria_label(if index == 0 {
            "Window start"
        } else {
            "Window end"
        })
        .aria_value(format!("{ms:.2} ms"))
        .focus_visible(|s| s.bg(with_alpha(THEME.colors.accent, THEME.opacity.window_focus)))
        .absolute()
        .debug_selector(move || format!("impulse-edge-{index}"))
        .left(relative(
            axis.fraction(axis.reference + ms)
                .clamp(margin, 1. - margin),
        ))
        .ml(ui(-6.))
        .w(ui(12.))
        .top(ui(40.))
        .bottom(ui(19.))
        .cursor(CursorStyle::ResizeLeftRight)
        .on_key_down(move |event, _, cx| {
            let step = match event.keystroke.key.as_str() {
                "left" => -0.05,
                "right" => 0.05,
                _ => return,
            };
            keys.update(cx, |s, cx| {
                s.move_to(index, s.edges[index] + step, axis);
                cx.notify();
            });
            cx.stop_propagation();
        })
        .on_mouse_down(MouseButton::Left, move |event, _, cx| {
            state.update(cx, |s, cx| {
                if event.click_count == 2 {
                    s.move_to(index, reset_ms, axis);
                    cx.notify();
                } else {
                    s.dragging = Some(index);
                }
            });
        })
        .child(
            div()
                .absolute()
                .left(ui(5.5))
                .w(ui(1.))
                .h_full()
                .bg(linear_gradient(
                    180.,
                    linear_color_stop(
                        with_alpha(THEME.plot.window_handle, THEME.opacity.window_top),
                        0.,
                    ),
                    linear_color_stop(
                        with_alpha(THEME.plot.window_handle, THEME.opacity.window_bottom),
                        1.,
                    ),
                )),
        )
        .child(
            div()
                .absolute()
                .bottom_0()
                .left(ui(2.))
                .w(ui(8.))
                .h(ui(9.))
                .rounded(ui(THEME.radius.small))
                .bg(rgb(THEME.plot.window_handle))
                .hover(|style| style.bg(rgb(THEME.colors.emphasis))),
        )
}

fn draw(
    data: &ImpulsePlot,
    edges: [f32; 2],
    bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let zoom = audio_toolkit_theme::interface_scale(window);
    let width = f32::from(bounds.size.width / zoom);
    let height = f32::from(bounds.size.height / zoom);
    if width < 50. || height < 48. {
        return;
    }
    let at = |x, y| bounds.origin + point(px(x), px(y)) * zoom;
    let rect = |x, y, w, h| Bounds::new(at(x, y), size(px(w * zoom), px(h * zoom)));
    let axis = data.axis;
    let x = |ms| width * axis.fraction(ms);
    let y = |value: f32| 30. + (1. - value) * (height - 40.) / 2.;
    grid(bounds, data.ticks_ms.iter().copied().map(x), window);
    let [left, right] = edges.map(|ms| x(axis.reference + ms).clamp(0., width));
    window.paint_quad(fill(
        rect(left, 20., right - left, height - 20.),
        with_alpha(THEME.plot.window_handle, THEME.opacity.window_fill),
    ));
    for i in (20..height as usize).step_by(6) {
        window.paint_quad(fill(
            crate::hairline(window, rect(x(axis.reference) - 0.5, i as f32, 1., 3.)),
            rgb(THEME.plot.reference),
        ));
    }

    for (trace, line_width) in data
        .secondary
        .iter()
        .map(|trace| (trace, 1.1))
        .chain([(&data.primary, 1.3)])
    {
        let arrival = axis.peak(trace);
        let mut path = PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
            line_width: line_width * zoom,
            line_join: LineJoin::Round,
            ..Default::default()
        }));
        for i in 0..=(width * 2.) as usize {
            let px = i as f32 / 2.;
            let t = axis.start + axis.span * px / width - arrival;
            let level = (trace.sample)(t);
            let p = at(px, y(level));
            if i == 0 {
                path.move_to(p);
            } else {
                path.line_to(p);
            }
        }
        if let Ok(path) = path.build() {
            window.paint_path(path, rgb(trace.color));
        }
    }
    let peak = &data.primary;
    window.paint_quad(fill(
        crate::hairline(window, rect(x(axis.peak(peak)) - 0.5, 0., 1., height)),
        rgba(THEME.plot.arrival_rgba),
    ));

    fade_edges(bounds, window);

    let mut label = |text: &str, color: u32, x, y: f32, center| {
        let mut run = window.text_style().to_run(text.len());
        run.color = rgb(color).into();
        let line = window.text_system().shape_line(
            text.to_owned().into(),
            px(THEME.font.plot) * zoom,
            &[run],
            None,
        );
        let offset = if center {
            f32::from(line.width / zoom) / 2.
        } else {
            0.
        };
        let _ = line.paint(
            at(x - offset, y - THEME.font.plot_line / 2.),
            px(THEME.font.plot_line) * zoom,
            TextAlign::Left,
            None,
            window,
            cx,
        );
    };
    for (i, text) in ["+1.0", "+0.5", "0.0", "−0.5", "−1.0"]
        .into_iter()
        .enumerate()
    {
        label(
            text,
            THEME.colors.caption,
            8.,
            y(1. - 0.5 * i as f32),
            false,
        );
    }
    for (i, &t) in data.ticks_ms.iter().enumerate() {
        let is_ref = axis.relative && t == 0.;
        let text = if is_ref {
            "Ref".to_owned()
        } else if i + 1 == data.ticks_ms.len() {
            format!("{t} ms")
        } else {
            t.to_string()
        };
        let pos = x(t).min(width - 22.);
        if pos >= 39. {
            label(
                &text,
                if is_ref {
                    THEME.plot.reference
                } else {
                    THEME.colors.caption
                },
                pos.round() + 0.5,
                height - 9.,
                true,
            );
        }
    }
}

pub(super) fn grid(bounds: Bounds<Pixels>, ticks: impl Iterator<Item = f32>, window: &mut Window) {
    let zoom = audio_toolkit_theme::interface_scale(window);
    let width = f32::from(bounds.size.width / zoom);
    let height = f32::from(bounds.size.height / zoom);
    let rect = |x, y, w, h| {
        Bounds::new(
            bounds.origin + point(px(x), px(y)) * zoom,
            size(px(w * zoom), px(h * zoom)),
        )
    };
    let y = |value: f32| 30. + (1. - value) * (height - 40.) / 2.;
    for tick in ticks {
        window.paint_quad(fill(
            crate::hairline(window, rect(tick.round(), 0., 1., height)),
            rgb(THEME.colors.surface),
        ));
    }
    for value in [-0.5, 0., 0.5] {
        let color = if value == 0. {
            THEME.colors.outline
        } else {
            THEME.colors.border
        };
        window.paint_quad(fill(
            crate::hairline(window, rect(0., y(value).round(), width, 1.)),
            rgb(color),
        ));
    }
}

pub(super) fn fade_edges(bounds: Bounds<Pixels>, window: &mut Window) {
    let zoom = audio_toolkit_theme::interface_scale(window);
    let width = f32::from(bounds.size.width / zoom);
    let height = f32::from(bounds.size.height / zoom);
    let rect = |x, y, w, h| {
        Bounds::new(
            bounds.origin + point(px(x), px(y)) * zoom,
            size(px(w * zoom), px(h * zoom)),
        )
    };
    for (bounds, angle) in [
        (rect(0., 0., 42., height), 90.),
        (rect(width - 42., 0., 42., height), 270.),
        (rect(0., 0., width, 28.), 180.),
        (rect(0., height - 28., width, 28.), 0.),
    ] {
        window.paint_quad(fill(
            bounds,
            linear_gradient(
                angle,
                linear_color_stop(rgb(THEME.colors.panel), 0.23),
                linear_color_stop(with_alpha(THEME.colors.panel, 0.), 1.),
            ),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragging_the_window_cannot_cross_the_other_edge() {
        let axis = ImpulseAxis {
            start: -1.5,
            span: 9.,
            reference: 0.,
            relative: true,
        };
        let mut window = TimeWindow {
            edges: [-0.8, 4.],
            dragging: None,
        };
        window.move_to(0, 10., axis);
        assert_eq!(window.edges, [3.75, 4.]);
        window.move_to(1, -3., axis);
        assert_eq!(window.edges, [3.75, 4.]);
        window.move_to(0, -3., axis);
        window.move_to(1, 15., axis);
        assert_eq!(window.edges, [-1.5, 7.5]);
    }
}
