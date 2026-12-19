use audio_toolkit_theme::THEME;
use gpui::{canvas, div, fill, point, prelude::*, px, rgb, size, Bounds, Div, Pixels};
use std::{cell::Cell, rc::Rc};

pub fn row() -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(px(18.))
        .gap(px(6.))
}

/// Read a control's current window bounds when an interaction starts.
pub fn control_bounds() -> (Rc<Cell<Bounds<Pixels>>>, impl IntoElement) {
    let bounds = Rc::new(Cell::new(Bounds::default()));
    let measure = bounds.clone();
    let probe = canvas(move |rect, _, _| measure.set(rect), |_, _, _, _| {})
        .absolute()
        .inset_0();
    (bounds, probe)
}

pub fn leader() -> impl IntoElement {
    canvas(
        |_, _, _| (),
        |bounds, (), window, _| {
            let width = f32::from(bounds.size.width) as usize;
            for x in (0..width).step_by(5) {
                let start = bounds.origin + point(px(x as f32), px(0.));
                let length = px((width - x).min(3) as f32);
                window.paint_quad(fill(
                    Bounds::new(start, size(length, px(1.))),
                    rgb(THEME.colors.strong_border),
                ));
            }
        },
    )
    .flex_1()
    .h(px(1.))
    .mt(px(5.))
}
