//! Shared desktop styles for the workspace, controls and plots.
mod trace_colors;
mod types;

use gpui::{px, rgb, App, Div, FontFeatureTag, FontFeatures, FontWeight, Styled};
use std::borrow::Cow;
pub use types::*;

/// Colors use 0xRRGGBB or 0xRRGGBBAA for fields ending in `_rgba`.
/// Sizes and line heights are in logical pixels.
pub static THEME: Theme = Theme {
    colors: Colors {
        base: 0x101011,
        panel: 0x171718,
        surface: 0x222224,
        border: 0x303032,
        text: 0xdddde0,
        muted: 0xa4a4a6,
        bright: 0xeeeeee,
        emphasis: 0xffffff,
        caption: 0xaaaaaa,
        value: 0xbcbcbf,
        hover: 0x39393a,
        // Also tints the focused pane, selected tab, selected trace and scrubber.
        accent: 0xb39aff,
    },
    font: Typography {
        family: "Atkinson Hyperlegible",
        body: 11.5,
        body_line: 14.0,
        title: 12.0,
        title_line: 15.0,
        compact: 11.0,
        caption: 10.5,
        caption_line: 13.0,
        small: 10.0,
        small_line: 12.0,
        meter_scale: 9.5,
        meter_clip: 9.0,
        plot: 10.5,
        plot_line: 12.0,
        regular: FontWeight::NORMAL,
        bold: FontWeight::BOLD,
    },
    radius: Radii {
        compass_mark: 1.,
        cursor_dot: 3.2,
        small: 2.0,
        control: 3.0,
        panel: 3.0,
        menu: 4.0,
        table: 4.0,
        group: 5.0,
    },
    opacity: Opacity {
        lifted_tile: 0.36,
        dock_preview: 0.16,
        disabled_button: 0.45,
        disabled_menu: 0.5,
        hidden_trace: 0.59,
        history_shade: 0.24,
        scrubber: 0.145,
        window_focus: 0.2,
    },
    controls: ControlColors {
        button: 0x39393b,
        button_border: 0x424244,
        button_hover: 0x49494c,
        button_pressed: 0x505054,
        field: 0x333335,
        field_hover: 0x3d3d40,
        editor: 0x272729,
        editor_selection: 0x594a88,
        leader: 0x414143,
        switch_off: 0x444447,
        slider_track: 0x515154,
        slider_thumb: 0xcccccc,
        capture: 0x3d3d40,
        shortcut_border: 0x626265,
        shortcut_text: 0xc4c4c6,
    },
    chrome: ChromeColors {
        grip: 0x838386,
        status: 0xb4b4b6,
        title_separator: 0x353537,
        tabs: 0x1b1b1d,
        tab_text: 0xababaf,
        tab_hover: 0x2a2a2d,
        device: 0x28282a,
        device_text: 0xdddddd,
        settings: 0xb6b6ba,
        menu: 0x252527,
        menu_border: 0x444447,
        menu_separator: 0x3c3c3e,
        footer_text: 0xa6a6a9,
        footer_active: 0xdadadc,
        key_text: 0xd9d9da,
        key_border: 0x57575a,
        window_close_rgba: 0xe81120ff,
        window_close_pressed_rgba: 0xe81120cc,
        window_close_text_rgba: 0xffffffcc,
        window_hover_rgba: 0xffffff14,
        window_pressed_rgba: 0xffffff0f,
    },
    table: TableColors {
        tree_heading: 0x19191b,
        tree_border: 0x0d0d0e,
        tree_arrow: 0xc8c8c9,
        tree_time: 0xc7c7c8,
        tree_alternate: 0x212122,
        tree_hover: 0x333336,
        alternate: 0x262628,
        difference_border: 0x424245,
        difference: 0x2c2c2e,
        key: 0xababaf,
        label: 0xc5c5c8,
        separator: 0x39393b,
    },
    meter: MeterColors {
        clip: 0xbc4043,
        clip_off: 0x171719,
        clip_text: 0x9b9ba0,
        track: 0x141415,
        normal: 0xababab,
        warning: 0xddaa00,
        overload: 0xff3333,
        peak: 0xf8f8f8,
        tick: 0x888888,
    },
    plot: PlotColors {
        label: 0xaaaab0,
        zero: 0x606062,
        horizontal: 0x323235,
        major: 0x303033,
        minor: 0x242427,
        cursor_rgba: 0xe5e5e5aa,
        coherence: 0xeabb68,
        coherence_off: 0xbbbbbb,
        coherence_border: 0x444444,
        spectrum: 0x60cfdf,
        reference: 0xf4ce81,
        window_top_rgba: 0x92afc699,
        window_bottom_rgba: 0x92afc64d,
        window_handle: 0x95adc2,
        window_fill_rgba: 0x87b7df12,
        arrival_rgba: 0xdadff090,
        history_horizontal_rgba: 0xdceaff33,
        history_vertical_rgba: 0xbec9ff21,
        history_cursor: 0xffe9cc,
        zoom_border: 0x3b3b3d,
        spectrogram: [
            0x000000, 0x10161c, 0x253846, 0x316e89, 0x47b3ac, 0xc1de76, 0xffaf54, 0xfb5941,
            0xfff1b1,
        ],
    },
    traces: TraceColors {
        live: 0x70d6e5,
        sequential: &[
            0xffe2ef, 0xffb9e2, 0xf290dc, 0xdb82fa, 0xb099ff, 0x8d99ff, 0x678fff,
        ],
        categorical: &[0xf6c970, 0x85d49e, 0xfa8f9b],
        generated_lightness: &[0.70, 0.78, 0.86],
        generated_chroma: &[0.10, 0.15],
        min_contrast: 6.,
    },
};

// Use the same sRGB mixes as the HTML reference. Changing the accent also
// changes all selection states without having to retune them independently.
impl Colors {
    pub fn selected(&self) -> u32 {
        mix(self.surface, self.accent, 18)
    }

    pub fn focus(&self) -> u32 {
        mix(self.border, self.accent, 41)
    }

    pub fn highlight(&self) -> u32 {
        mix(self.panel, self.accent, 15)
    }

    pub fn selected_text(&self) -> u32 {
        mix(self.emphasis, self.accent, 46)
    }
}

fn mix(base: u32, tint: u32, percent: u32) -> u32 {
    let channel = |shift: u32| {
        let a = (base >> shift) & 255;
        let b = (tint >> shift) & 255;
        (a * (100 - percent) + b * percent + 50) / 100
    };
    (channel(16) << 16) | (channel(8) << 8) | channel(0)
}

pub fn with_alpha(color: u32, opacity: f32) -> gpui::Rgba {
    gpui::rgba((color << 8) | (opacity.clamp(0., 1.) * 255.).round() as u32)
}

pub fn load_fonts(cx: &App) {
    cx.text_system()
        .add_fonts(vec![
            Cow::Borrowed(include_bytes!(
                "../assets/fonts/atkinson-hyperlegible-latin-400-normal.ttf"
            )),
            Cow::Borrowed(include_bytes!(
                "../assets/fonts/atkinson-hyperlegible-latin-700-normal.ttf"
            )),
        ])
        .expect("bundled Atkinson Hyperlegible fonts");
}

pub fn root_style(root: Div) -> Div {
    root.font_family(THEME.font.family)
        .font_features(FontFeatures::new([(
            FontFeatureTag::expect_valid(*b"tnum"),
            1,
        )]))
        .font_weight(THEME.font.regular)
        .text_size(px(THEME.font.body))
        .line_height(px(THEME.font.body_line))
        .text_color(rgb(THEME.colors.text))
        .bg(rgb(THEME.colors.base))
}
