use crate::{field::bounds_probe, Scale};
use audio_toolkit_theme::{ui, THEME};
use gpui::accesskit::ActionData;
use gpui::{
    div, prelude::*, px, relative, rgb, AccessibleAction, Bounds, Context, Div, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Role,
};
use std::{cell::Cell, rc::Rc};

const THUMB: f32 = 9.;

/// A controlled slider. Steps are expressed in the caller's units.
#[derive(Clone, Copy)]
pub struct Slider<S> {
    id: &'static str,
    label: &'static str,
    value: f32,
    scale: S,
    step: f32,
}

/// Keep this on the owning view to track the pointer beyond the control's bounds.
#[derive(Clone)]
pub struct SliderDrag<S> {
    slider: Slider<S>,
    bounds: TrackBounds,
}

type TrackBounds = Rc<Cell<Bounds<Pixels>>>;

type Press = Box<dyn Fn(&(TrackBounds, Pixels), &mut gpui::Window, &mut gpui::App)>;

#[derive(IntoElement)]
struct SliderTrack {
    id: &'static str,
    control: gpui::Stateful<Div>,
    press: Press,
}

impl RenderOnce for SliderTrack {
    fn render(self, window: &mut gpui::Window, cx: &mut gpui::App) -> impl IntoElement {
        // Keep the dragged track's bounds current across layout changes. GPUI
        // scopes the key to its parent, including separate copies of a tile.
        let state = window.use_keyed_state(self.id, cx, |_, _| TrackBounds::default());
        let bounds = state.read(cx).clone();
        self.control
            .child(bounds_probe(bounds.clone()))
            .on_mouse_down(
                MouseButton::Left,
                move |event: &MouseDownEvent, window, cx| {
                    (self.press)(&(bounds.clone(), event.position.x), window, cx);
                },
            )
    }
}

impl<S: Scale> SliderDrag<S> {
    /// Attach to the root so movement and release still reach the control outside its track.
    pub fn track<T: 'static>(
        self,
        root: Div,
        cx: &mut Context<T>,
        change: impl Fn(&mut T, f32) + 'static,
        finish: impl Fn(&mut T) + Copy + 'static,
    ) -> Div {
        let release =
            move |this: &mut T, _: &MouseUpEvent, _: &mut gpui::Window, cx: &mut Context<T>| {
                finish(this);
                cx.notify();
            };
        root.on_mouse_move(
            cx.listener(move |this, event: &MouseMoveEvent, window, cx| {
                if event.dragging() {
                    change(
                        this,
                        self.value_at(
                            event.position.x,
                            audio_toolkit_theme::interface_scale(window),
                        ),
                    );
                } else {
                    finish(this);
                }
                cx.notify();
            }),
        )
        .on_mouse_up(MouseButton::Left, cx.listener(release))
        .on_mouse_up_out(MouseButton::Left, cx.listener(release))
    }

    pub fn original(&self) -> f32 {
        self.slider.value
    }

    fn value_at(&self, x: Pixels, zoom: f32) -> f32 {
        let bounds = self.bounds.get();
        let travel = (bounds.size.width - px(THUMB) * zoom).max(px(1.));
        let position = (x - bounds.left() - px(THUMB / 2.) * zoom) / travel;
        self.slider.at(position)
    }
}

impl<S: Scale> Slider<S> {
    pub fn new(id: &'static str, label: &'static str, value: f32, scale: S, step: f32) -> Self {
        assert!(value.is_finite());
        assert!(step > 0. && step.is_finite());
        let value = value.clamp(scale.value(0.), scale.value(1.));
        Self {
            id,
            label,
            value,
            scale,
            step,
        }
    }

    // Reconstruct each stop from its index to avoid accumulating rounding errors.
    fn nearest_index(self, value: f32) -> f64 {
        ((f64::from(value) - f64::from(self.scale.value(0.))) / f64::from(self.step)).round()
    }

    fn stop(self, index: f64) -> f32 {
        let min = self.scale.value(0.);
        let value = f64::from(min) + index * f64::from(self.step);
        (value as f32).clamp(min, self.scale.value(1.))
    }

    fn snap(self, value: f32) -> f32 {
        let max = self.scale.value(1.);
        let value = value.clamp(self.scale.value(0.), max);
        let nearest = self.stop(self.nearest_index(value));
        // A shorter final interval still has a selectable upper endpoint.
        if max - value <= (nearest - value).abs() {
            max
        } else {
            nearest
        }
    }

    fn adjacent(self, direction: f64) -> f32 {
        let index = self.nearest_index(self.value);
        let nearest = self.stop(index);
        // Unit conversion error grows with magnitude. Limit the tolerance to a
        // fraction of the step and preserve even a very short final interval.
        let tolerance = (nearest.abs() * f32::EPSILON * 2.)
            .clamp(self.step * 1e-4, self.step * 0.25)
            .min((self.scale.value(1.) - nearest) / 2.);
        let distance = f64::from(nearest - self.value) * direction;
        if distance > f64::from(tolerance) {
            nearest
        } else {
            self.stop(index + direction)
        }
    }

    fn at(self, position: f32) -> f32 {
        self.snap(self.scale.value(position.clamp(0., 1.)))
    }

    fn accessible_value(self, data: Option<&ActionData>) -> Option<f32> {
        let ActionData::NumericValue(value) = data? else {
            return None;
        };
        value.is_finite().then(|| self.snap(*value as f32))
    }

    pub fn render<T: 'static>(
        self,
        cx: &mut Context<T>,
        begin: impl Fn(&mut T, SliderDrag<S>) + 'static,
        change: impl Fn(&mut T, f32) + Copy + 'static,
    ) -> impl IntoElement {
        let id = self.id;
        let (min, max) = (self.scale.value(0.), self.scale.value(1.));
        let fraction = self.scale.position(self.value).clamp(0., 1.);
        let listener = || {
            cx.listener(move |this, value: &f32, _, cx| {
                change(this, *value);
                cx.notify();
            })
        };
        let increment = listener();
        let decrement = listener();
        let set_value = listener();
        let control = div()
            .id(id)
            .debug_selector(move || id.into())
            .role(Role::Slider)
            .aria_label(self.label)
            .aria_orientation(gpui::Orientation::Horizontal)
            .on_a11y_action(AccessibleAction::Increment, move |_, window, cx| {
                increment(&self.adjacent(1.), window, cx)
            })
            .on_a11y_action(AccessibleAction::Decrement, move |_, window, cx| {
                decrement(&self.adjacent(-1.), window, cx)
            })
            .on_a11y_action(AccessibleAction::SetValue, move |data, window, cx| {
                if let Some(value) = self.accessible_value(data) {
                    set_value(&value, window, cx);
                }
            })
            .aria_min_numeric_value(min.into())
            .aria_max_numeric_value(max.into())
            .aria_numeric_value(self.value.into())
            .aria_numeric_value_step(self.step.into())
            .flex()
            .items_center()
            .flex_1()
            .h_full()
            .focusable()
            .tab_stop(true)
            .focus_visible(|s| s.bg(rgb(THEME.colors.selected())))
            .cursor_pointer()
            .group(id)
            .child(
                div()
                    .flex_1()
                    .h(ui(4.))
                    .pr(ui(THUMB))
                    .bg(rgb(THEME.colors.pressed))
                    .child(
                        div()
                            .relative()
                            .left(relative(fraction))
                            .top(ui(-4.))
                            .w(ui(THUMB))
                            .h(ui(12.))
                            .rounded(ui(THEME.radius.small))
                            .bg(rgb(THEME.colors.label))
                            .group_hover(id, |s| s.bg(rgb(THEME.colors.accent))),
                    ),
            )
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                let value = match event.keystroke.key.as_str() {
                    "left" | "down" => self.adjacent(-1.),
                    "right" | "up" => self.adjacent(1.),
                    "home" => min,
                    "end" => max,
                    _ => return,
                };
                change(this, value);
                window.prevent_default();
                cx.stop_propagation();
                cx.notify();
            }));
        let press = cx.listener(
            move |this, (bounds, x): &(TrackBounds, Pixels), window, cx| {
                let drag = SliderDrag {
                    slider: self,
                    bounds: bounds.clone(),
                };
                let value = drag.value_at(*x, audio_toolkit_theme::interface_scale(window));
                begin(this, drag);
                change(this, value);
                cx.notify();
            },
        );
        SliderTrack {
            id,
            control,
            press: Box::new(press),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Linear, Logarithmic};
    use gpui::{point, size};

    #[test]
    fn dragging_uses_thumb_center_and_clamps_to_both_ends() {
        let drag = SliderDrag {
            slider: Slider::new("test", "Value", 5., Logarithmic::new(1., 100.), 1.),
            bounds: Rc::new(Cell::new(Bounds::new(
                point(px(10.), px(0.)),
                size(px(109.), px(18.)),
            ))),
        };
        assert_eq!(drag.original(), 5.);
        assert_eq!(drag.value_at(px(10.), 1.), 1.);
        assert_eq!(drag.value_at(px(64.5), 1.), 10.);
        assert_eq!(drag.value_at(px(120.), 1.), 100.);
    }

    #[test]
    fn pointer_steps_start_at_minimum_and_preserve_the_last_endpoint() {
        let slider = Slider::new("test", "Value", 1., Linear::new(1., 10.), 2.);
        assert_eq!(slider.at(0.5), 5.);
        assert_eq!(slider.at(1.), 10.);
    }

    #[test]
    fn end_then_left_returns_to_the_last_regular_step() {
        for max in [9_f32.next_up(), 9.25, 10., 10.75, 11.] {
            let mut slider = Slider::new("test", "Value", max, Linear::new(1., max), 2.);
            slider.value = slider.adjacent(-1.);
            assert_eq!(slider.value, 9.);
            assert_eq!(slider.adjacent(1.), max);
            assert_eq!(slider.adjacent(-1.), 7.);
        }
    }

    #[test]
    fn arrow_keys_advance_after_unit_conversions() {
        for (label, min, max, factor) in [("Percent", 0, 100, 100.), ("Hz", 20, 20_000, 1000.)] {
            let scale = Linear::new(min as f32, max as f32);
            for value in (min + 1)..max {
                let value = value as f32;
                let stored = value / factor;
                let slider = Slider::new("test", label, stored * factor, scale, 1.);
                assert_eq!(slider.adjacent(-1.), value - 1.);
                assert_eq!(slider.adjacent(1.), value + 1.);
            }
        }
    }

    #[test]
    fn fractional_steps_do_not_drift() {
        let mut slider = Slider::new("test", "Value", 0., Linear::new(0., 1.), 0.1);
        for _ in 0..10 {
            slider.value = slider.adjacent(1.);
        }
        assert_eq!(slider.value, 1.);
        for _ in 0..10 {
            slider.value = slider.adjacent(-1.);
        }
        assert_eq!(slider.value, 0.);
    }

    #[test]
    fn accessibility_sets_numeric_values_in_the_same_units_as_the_pointer() {
        let slider = Slider::new("test", "Value", 1., Linear::new(1., 10.), 2.);
        let set = |number| slider.accessible_value(Some(&ActionData::NumericValue(number)));
        assert_eq!(set(5.5), Some(slider.at(0.5)));
        assert_eq!(set(9.8), Some(10.));
        assert_eq!(set(-f64::MAX), Some(1.));
        assert_eq!(set(f64::MAX), Some(10.));
        for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(set(invalid), None);
        }
        assert_eq!(slider.accessible_value(None), None);
        assert_eq!(
            slider.accessible_value(Some(&ActionData::Value("2".into()))),
            None
        );
    }
}
