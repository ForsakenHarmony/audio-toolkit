use crate::scale::position;
use audio_toolkit_theme::{ui, THEME};
use gpui::{canvas, div, fill, point, prelude::*, px, rgb, size, Bounds, Div};

/// A sample peak in dBFS and an optional peak-hold marker on the same scale.
pub fn level_bar(db: f32, hold: Option<f32>) -> Div {
    div()
        .h(ui(10.))
        .p(ui(2.))
        .rounded(ui(THEME.radius.control))
        .bg(rgb(THEME.colors.base))
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, (), window, _| {
                    let width = bounds.size.width;
                    if width <= px(0.) {
                        return;
                    }
                    let mut paint = |start, end, color| {
                        window.paint_quad(fill(
                            Bounds::new(
                                bounds.origin + point(start, px(0.)),
                                size(end - start, bounds.size.height),
                            ),
                            rgb(color),
                        ));
                    };
                    for (low, high, color) in [
                        (-60., -6., THEME.meter.signal),
                        (-6., 0., THEME.meter.warning),
                    ] {
                        if db <= low {
                            break;
                        }
                        paint(width * position(low), width * position(db.min(high)), color);
                    }
                    if db > -60. {
                        let end = width * position(db);
                        paint((end - px(1.)).max(px(0.)), end, THEME.meter.tip);
                    }
                    if let Some(peak) = hold.filter(|&value| value > -60.) {
                        let marker = px(2.).min(width);
                        let start = (width * position(peak)).min(width - marker);
                        paint(start, start + marker, THEME.colors.emphasis);
                    }
                },
            )
            .size_full(),
        )
}
