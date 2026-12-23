use audio_toolkit_theme::THEME;
use gpui::{container_query, div, prelude::*, px, relative, rgb, Div};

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
    scale(&[-60, -40, -20, -12, -6, 0], false)
}

pub(super) fn compact_meter_scale() -> Div {
    div()
        .h(px(17.))
        .flex_none()
        .child(container_query(|size, _, _| {
            let labels: &[i32] = if size.width >= px(90.) {
                &[-60, -20, -6, 0]
            } else if size.width >= px(38.) {
                &[-60, 0]
            } else {
                &[]
            };
            scale(labels, true).w_full()
        }))
}

fn scale(labels: &'static [i32], compact: bool) -> Div {
    div().h(px(17.)).flex_none().px(px(2.)).child(
        div()
            .relative()
            .size_full()
            .text_color(rgb(THEME.colors.caption))
            .text_size(px(THEME.font.meter_scale))
            .children(
                [-60, -50, -40, -30, -20, -16, -12, -9, -6, -3, 0].map(|db| {
                    let tick = || div().w(px(1.)).bg(rgb(THEME.colors.faint));
                    let mark = div().absolute().left(relative(position(db as f32)));
                    let label = labels.contains(&db);
                    if !label && !compact {
                        return mark.top(px(6.)).child(tick().h(px(5.)));
                    }
                    let mark = mark
                        .h_full()
                        .flex()
                        .flex_col()
                        .justify_between()
                        .child(tick().h(px(2.)))
                        .child(tick().h(px(2.)));
                    if !label {
                        return mark;
                    }
                    let offset = match db {
                        -60 => 0.,
                        0 => -20.,
                        _ => -10.,
                    };
                    mark.child(
                        div()
                            .absolute()
                            .top(px(3.))
                            .left(px(offset))
                            .w(px(20.))
                            .line_height(px(11.))
                            .when(db == 0, |v| v.text_right())
                            .when(db != 0 && db != -60, |v| v.text_center())
                            .debug_selector(move || format!("meter-tick-{db}"))
                            .child(db.to_string()),
                    )
                }),
            ),
    )
}
