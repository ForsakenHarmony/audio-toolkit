use audio_toolkit_theme::{ui, THEME};
use audio_toolkit_ui::{row, swatch};
use gpui::{div, prelude::*, rgb, Div};

/// Magnitude at the cursor, omitted when the response has a gap.
pub fn magnitude_readout(db: Option<f64>) -> String {
    db.map_or_else(|| "—".into(), |db| format!("{db:+.2} dB"))
}

/// Peak time shared by the Project column and impulse legend.
pub fn impulse_peak_readout(seconds: Option<f64>) -> String {
    seconds.map_or_else(|| "—".into(), |time| format!("{:.2} ms", time * 1000.))
}

/// A trace key with an optional color-matched reading.
pub fn trace_key(color: u32, name: String, reading: Option<String>) -> Div {
    row()
        .gap(ui(4.))
        .text_size(ui(THEME.font.compact))
        .whitespace_nowrap()
        .child(swatch(color, false))
        .child(div().min_w_0().truncate().child(name))
        .when_some(reading, |key, reading| {
            key.child(
                div()
                    .flex_none()
                    .text_color(rgb(color))
                    .debug_selector(|| format!("trace-reading-{reading}"))
                    .child(reading),
            )
        })
}
