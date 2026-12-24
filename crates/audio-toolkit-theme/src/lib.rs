//! Shared desktop styles for the workspace, controls and plots.
pub mod palette;
mod types;

use gpui::{px, rgb, App, Div, FontFeatureTag, FontFeatures, FontWeight, Styled};
use std::borrow::Cow;
pub use types::*;

pub const BASE_REM: f32 = 16.;

/// A design length at the user's interface scale. Keep measured window
/// coordinates and device-pixel hairlines in GPUI pixels.
pub fn ui(value: f32) -> gpui::Rems {
    gpui::rems(value / BASE_REM)
}

pub fn interface_scale(window: &gpui::Window) -> f32 {
    window.rem_size() / px(BASE_REM)
}

/// Colors use 0xRRGGBB or 0xRRGGBBAA for fields ending in `_rgba`.
/// Sizes and line heights are in logical pixels.
pub static THEME: Theme = Theme {
    colors: Colors {
        base: 0x101011,
        panel: 0x171718,
        subtle: 0x1b1b1d,
        surface: 0x222224,
        raised: 0x272729,
        border: 0x303032,
        field: 0x333335,
        button: 0x39393b,
        hover: 0x3d3d40,
        strong_border: 0x434346,
        button_hover: 0x49494c,
        pressed: 0x505054,
        outline: 0x606062,
        faint: 0x838386,
        muted: 0xa4a4a6,
        caption: 0xababaf,
        value: 0xbcbcbf,
        label: 0xc7c7c9,
        text: 0xdddde0,
        bright: 0xeeeeee,
        emphasis: 0xffffff,
        accent: 0xb39aff,
        signal: 0x70d6e5,
        window_close: 0xe81120,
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
        window_top: 0.6,
        window_bottom: 0.3,
        window_fill: 0.07,
        caption_close_pressed: 0.8,
        caption_hover: 0.08,
        caption_pressed: 0.06,
    },
    meter: MeterColors {
        clip: 0xff565c,
        warning: 0xedbb4c,
        signal: 0x76d997,
        tip: 0xd3f7de,
    },
    plot: PlotColors {
        cursor_rgba: 0xe5e5e5aa,
        coherence: 0xeabb68,
        reference: 0xf4ce81,
        window_handle: 0x92afc6,
        arrival_rgba: 0xdadff090,
        history_horizontal_rgba: 0xdceaff33,
        history_vertical_rgba: 0xbec9ff21,
        history_cursor: 0xffe9cc,
        spectrogram: &[
            0x000000, 0x10161c, 0x253846, 0x316e89, 0x47b3ac, 0xc1de76, 0xffaf54, 0xfb5941,
            0xfff1b1,
        ],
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

    pub fn editor_selection(&self) -> u32 {
        mix(self.panel, self.accent, 42)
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
        .text_size(ui(THEME.font.body))
        .line_height(ui(THEME.font.body_line))
        .text_color(rgb(THEME.colors.text))
        .bg(rgb(THEME.colors.base))
}
