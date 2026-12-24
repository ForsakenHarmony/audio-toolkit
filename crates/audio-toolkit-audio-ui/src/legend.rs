use audio_toolkit_theme::THEME;
use audio_toolkit_ui::{row, swatch};
use gpui::{div, prelude::*, px, rgb, Div};

/// Magnitude at the cursor, omitted when the response has a gap.
pub fn magnitude_readout(db: Option<f64>) -> String {
    db.map_or_else(|| "—".into(), |db| format!("{db:+.2} dB"))
}

/// Peak time shared by the Project column and impulse legend.
pub fn impulse_peak_readout(seconds: Option<f64>) -> String {
    seconds.map_or_else(|| "—".into(), |time| format!("{:.2} ms", time * 1000.))
}

/// A trace key with optional source details and a color-matched reading.
pub fn trace_key(color: u32, name: String, source: Option<String>, reading: Option<String>) -> Div {
    row()
        .gap(px(4.))
        .text_size(px(THEME.font.compact))
        .whitespace_nowrap()
        .child(swatch(color, false))
        .child(div().flex_none().child(name))
        .when_some(source, |key, source| {
            key.flex_1().min_w_0().justify_center().child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(rgb(THEME.colors.text))
                    .child(source),
            )
        })
        .when_some(reading, |key, reading| {
            key.child(div().flex_none().text_color(rgb(color)).child(reading))
        })
}
