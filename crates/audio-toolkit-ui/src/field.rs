use audio_toolkit_theme::{ui, THEME};
use gpui::{canvas, div, fill, point, prelude::*, px, rgb, size, Bounds, Div, Pixels};
use std::{cell::Cell, rc::Rc};

pub fn row() -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(ui(crate::CONTROL_HEIGHT))
        .gap(ui(6.))
}

/// Read a control's current window bounds when an interaction starts.
pub fn control_bounds() -> (Rc<Cell<Bounds<Pixels>>>, impl IntoElement) {
    let bounds = Rc::new(Cell::new(Bounds::default()));
    let probe = bounds_probe(bounds.clone());
    (bounds, probe)
}

pub(crate) fn bounds_probe(bounds: Rc<Cell<Bounds<Pixels>>>) -> impl IntoElement {
    canvas(move |rect, _, _| bounds.set(rect), |_, _, _, _| {})
        .absolute()
        .inset_0()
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
    .h(ui(1.))
    .mt(ui(5.))
}

/// Label and trailing control connected by a flexible dotted leader.
pub fn field(label: impl IntoElement, control: impl IntoElement) -> Div {
    crate::scrollable_form::report_bounds(row().child(label).child(leader()).child(control))
}

pub fn slider_field(
    label: impl IntoElement,
    slider: impl IntoElement,
    value: impl IntoElement,
) -> Div {
    crate::scrollable_form::report_bounds(
        row().child(label).child(slider).child(
            div()
                .w(ui(61.))
                .max_w(gpui::relative(0.4))
                .text_right()
                .text_size(ui(THEME.font.caption))
                .child(value),
        ),
    )
}

/// Give the slider a full row in narrow panels.
pub fn stacked_slider_field(
    label: impl IntoElement,
    slider: impl IntoElement,
    value: impl IntoElement,
) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .child(caption_row().child(label).child(value))
        .child(crate::scrollable_form::report_bounds(row().child(slider)))
}

pub fn caption_row() -> Div {
    row()
        .h(ui(15.))
        .justify_between()
        .text_color(rgb(THEME.colors.caption))
        .text_size(ui(THEME.font.caption))
}
