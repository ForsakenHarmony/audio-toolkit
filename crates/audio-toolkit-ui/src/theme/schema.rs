//! The typed schema for the built-in theme and optional user overrides.
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    pub colors: Colors,
    pub font: Typography,
    pub radius: Radii,
    pub opacity: Opacity,
    pub controls: ControlColors,
    pub chrome: ChromeColors,
    pub table: TableColors,
    pub meter: MeterColors,
    pub plot: PlotColors,
    pub traces: TraceColors,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Colors {
    pub base: u32,
    pub panel: u32,
    pub surface: u32,
    pub border: u32,
    pub text: u32,
    pub muted: u32,
    pub bright: u32,
    pub emphasis: u32,
    pub caption: u32,
    pub value: u32,
    pub hover: u32,
    pub accent: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Typography {
    pub family: String,
    pub body: f32,
    pub body_line: f32,
    pub title: f32,
    pub title_line: f32,
    pub compact: f32,
    pub caption: f32,
    pub caption_line: f32,
    pub small: f32,
    pub small_line: f32,
    pub meter_scale: f32,
    pub meter_clip: f32,
    pub plot: f32,
    pub plot_line: f32,
    pub regular_weight: u32,
    pub bold_weight: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Radii {
    pub small: f32,
    pub control: f32,
    pub panel: f32,
    pub menu: f32,
    pub table: f32,
    pub group: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Opacity {
    pub disabled_button: f32,
    pub disabled_menu: f32,
    pub hidden_trace: f32,
    pub history_shade: f32,
    pub scrubber: f32,
    pub window_focus: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlColors {
    pub button: u32,
    pub button_border: u32,
    pub button_hover: u32,
    pub button_pressed: u32,
    pub field: u32,
    pub field_hover: u32,
    pub editor: u32,
    pub editor_selection: u32,
    pub leader: u32,
    pub switch_off: u32,
    pub slider_track: u32,
    pub slider_thumb: u32,
    pub capture: u32,
    pub shortcut_border: u32,
    pub shortcut_text: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChromeColors {
    pub grip: u32,
    pub status: u32,
    pub title_separator: u32,
    pub tabs: u32,
    pub tab_text: u32,
    pub tab_hover: u32,
    pub device: u32,
    pub device_text: u32,
    pub settings: u32,
    pub menu: u32,
    pub menu_border: u32,
    pub menu_separator: u32,
    pub footer_text: u32,
    pub footer_active: u32,
    pub key_text: u32,
    pub key_border: u32,
    pub window_close_rgba: u32,
    pub window_close_pressed_rgba: u32,
    pub window_close_text_rgba: u32,
    pub window_hover_rgba: u32,
    pub window_pressed_rgba: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableColors {
    pub tree_heading: u32,
    pub tree_border: u32,
    pub tree_arrow: u32,
    pub tree_time: u32,
    pub tree_alternate: u32,
    pub tree_hover: u32,
    pub alternate: u32,
    pub difference_border: u32,
    pub difference: u32,
    pub key: u32,
    pub label: u32,
    pub separator: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeterColors {
    pub clip: u32,
    pub clip_off: u32,
    pub clip_text: u32,
    pub track: u32,
    pub normal: u32,
    pub warning: u32,
    pub overload: u32,
    pub peak: u32,
    pub tick: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlotColors {
    pub label: u32,
    pub zero: u32,
    pub horizontal: u32,
    pub major: u32,
    pub minor: u32,
    pub cursor_rgba: u32,
    pub coherence: u32,
    pub coherence_off: u32,
    pub coherence_border: u32,
    pub spectrum: u32,
    pub reference: u32,
    pub window_top_rgba: u32,
    pub window_bottom_rgba: u32,
    pub window_handle: u32,
    pub window_fill_rgba: u32,
    pub arrival_rgba: u32,
    pub history_horizontal_rgba: u32,
    pub history_vertical_rgba: u32,
    pub history_cursor: u32,
    pub zoom_border: u32,
    pub spectrogram: [u32; 9],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TraceColors {
    pub live: u32,
    pub angles: [u32; 7],
    pub listening: [u32; 3],
    pub takes: [u32; 5],
}
