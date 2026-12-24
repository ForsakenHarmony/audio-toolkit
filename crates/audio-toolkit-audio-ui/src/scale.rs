use audio_toolkit_theme::{ui, THEME};
use gpui::{canvas, div, point, prelude::*, px, relative, rgb, Div, TextAlign};

// Reserve half the meter for the upper 20 dB.
pub(super) fn position(db: f32) -> f32 {
    let db = db.clamp(-60., 0.);
    if db < -20. {
        (db + 60.) / 80.
    } else {
        1. + db / 40.
    }
}

/// Shared horizontal scale between the playback and input rows.
pub fn meter_scale() -> Div {
    div().h(ui(17.)).flex_none().px(ui(2.)).child(
        div()
            .relative()
            .size_full()
            .text_color(rgb(THEME.colors.caption))
            .child(labels())
            .children(
                [-60, -50, -40, -30, -20, -16, -12, -9, -6, -3, 0].map(|db| {
                    let tick = || div().w(ui(1.)).bg(rgb(THEME.colors.faint));
                    let mark = div().absolute().left(relative(position(db as f32)));
                    if matches!(db, -50 | -30 | -16 | -9 | -3) {
                        return mark.top(ui(6.)).child(tick().h(ui(5.)));
                    }
                    mark.h_full()
                        .flex()
                        .flex_col()
                        .justify_between()
                        .child(tick().h(ui(2.)))
                        .child(tick().h(ui(2.)))
                }),
            ),
    )
}

fn labels() -> impl IntoElement {
    canvas(
        |_, _, _| (),
        |bounds, (), window, cx| {
            let zoom = audio_toolkit_theme::interface_scale(window);
            let width = bounds.size.width;
            // Keep the end points and the change in scale at −20 dB
            // when the meter is too short for all six labels.
            let labels: &[i32] = if width >= px(124.) * zoom {
                &[-60, -40, -20, -12, -6, 0]
            } else if width >= px(62.) * zoom {
                &[-60, -20, 0]
            } else {
                &[0]
            };
            for &db in labels {
                let text = db.to_string();
                let run = window.text_style().to_run(text.len());
                let label = window.text_system().shape_line(
                    text.into(),
                    px(THEME.font.meter_scale) * zoom,
                    &[run],
                    None,
                );
                let x = match db {
                    -60 => px(0.),
                    0 => width - label.width,
                    _ => width * position(db as f32) - label.width / 2.,
                };
                let _ = label.paint(
                    bounds.origin + point(x, px(3.) * zoom),
                    px(11.) * zoom,
                    TextAlign::Left,
                    None,
                    window,
                    cx,
                );
            }
        },
    )
    .absolute()
    .inset_0()
}
