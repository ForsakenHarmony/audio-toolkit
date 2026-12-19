pub struct Theme {
    pub colors: Colors,
    pub font: Typography,
    pub radius: Radii,
    pub opacity: Opacity,
    pub meter: MeterColors,
    pub plot: PlotColors,
}

pub struct Colors {
    pub base: u32,
    pub panel: u32,
    pub subtle: u32,
    pub surface: u32,
    pub raised: u32,
    pub border: u32,
    pub field: u32,
    pub button: u32,
    pub hover: u32,
    pub strong_border: u32,
    pub button_hover: u32,
    pub pressed: u32,
    pub outline: u32,
    pub faint: u32,
    pub muted: u32,
    pub caption: u32,
    pub value: u32,
    pub label: u32,
    pub text: u32,
    pub bright: u32,
    pub emphasis: u32,
    pub accent: u32,
    pub signal: u32,
    pub window_close: u32,
}

pub struct Typography {
    pub family: &'static str,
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
    pub regular: gpui::FontWeight,
    pub bold: gpui::FontWeight,
}

pub struct Radii {
    pub compass_mark: f32,
    pub cursor_dot: f32,
    pub small: f32,
    pub control: f32,
    pub panel: f32,
    pub menu: f32,
    pub table: f32,
    pub group: f32,
}

pub struct Opacity {
    pub lifted_tile: f32,
    pub dock_preview: f32,
    pub disabled_button: f32,
    pub disabled_menu: f32,
    pub hidden_trace: f32,
    pub history_shade: f32,
    pub scrubber: f32,
    pub window_focus: f32,
    pub window_top: f32,
    pub window_bottom: f32,
    pub window_fill: f32,
    pub caption_close_pressed: f32,
    pub caption_hover: f32,
    pub caption_pressed: f32,
}

pub struct MeterColors {
    pub clip: u32,
    pub warning: u32,
    pub overload: u32,
}

pub struct PlotColors {
    pub cursor_rgba: u32,
    pub coherence: u32,
    pub reference: u32,
    pub window_handle: u32,
    pub arrival_rgba: u32,
    pub history_horizontal_rgba: u32,
    pub history_vertical_rgba: u32,
    pub history_cursor: u32,
    pub spectrogram: &'static [u32],
}
