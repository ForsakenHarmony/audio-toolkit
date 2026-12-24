use gpui::{div, prelude::*, Context, Div, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels};

/// A frequency plot follows the pointer until clicked. The host can share the
/// pinned position across multiple views of a measurement.
pub fn cursor_surface<T: 'static>(
    pinned: bool,
    cx: &mut Context<T>,
    update: impl Fn(&mut T, f32, bool, &mut Context<T>) + Copy + 'static,
) -> Div {
    // Use the laid-out plot edges, which GPUI snaps to the display's pixel grid.
    let (bounds, probe) = audio_toolkit_ui::control_bounds();
    let at = move |x: Pixels| {
        let plot = bounds.get();
        super::frequency_at(((x - plot.left()) / plot.size.width).clamp(0., 1.))
    };
    let hover = at.clone();
    div()
        .relative()
        .child(probe)
        .cursor(gpui::CursorStyle::Crosshair)
        .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
            if !pinned && !event.dragging() {
                update(this, hover(event.position.x), false, cx);
            }
        }))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                update(this, at(event.position.x), !pinned, cx);
            }),
        )
}
