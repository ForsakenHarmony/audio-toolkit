use gpui::{div, prelude::*, Context, Div, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels};

/// A frequency plot follows the pointer until clicked. The host can share the
/// pinned position across multiple views of a measurement.
pub fn cursor_surface<T: 'static>(
    pinned: bool,
    fraction: impl Fn(Pixels) -> f32 + Copy + 'static,
    cx: &mut Context<T>,
    update: impl Fn(&mut T, f32, bool, &mut Context<T>) + Copy + 'static,
) -> Div {
    let at = move |x| super::frequency_at(fraction(x));
    div()
        .cursor(gpui::CursorStyle::Crosshair)
        .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
            if !pinned && !event.dragging() {
                update(this, at(event.position.x), false, cx);
            }
        }))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                update(this, at(event.position.x), !pinned, cx);
            }),
        )
}
