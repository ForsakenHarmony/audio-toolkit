use audio_toolkit_theme::THEME;
use gpui::{div, prelude::*, px, relative, rgb, Div};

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
                    if matches!(db, -50 | -30 | -16 | -9 | -3) {
                        return mark.top(px(6.)).child(tick().h(px(5.)));
                    }
                    let offset = match db {
                        -60 => 0.,
                        0 => -20.,
                        _ => -10.,
                    };
                    mark.h_full()
                        .flex()
                        .flex_col()
                        .justify_between()
                        .child(tick().h(px(2.)))
                        .child(
                            div()
                                .absolute()
                                .top(px(3.))
                                .left(px(offset))
                                .w(px(20.))
                                .line_height(px(11.))
                                .when(db == 0, |v| v.text_right())
                                .when(db != 0 && db != -60, |v| v.text_center())
                                .child(db.to_string()),
                        )
                        .child(tick().h(px(2.)))
                }),
            ),
    )
}
