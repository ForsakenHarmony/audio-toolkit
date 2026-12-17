//! Shared palette and typography.
use gpui::{px, rgb, App, Div, FontFeatureTag, FontFeatures, Styled};
use std::borrow::Cow;

pub const BASE: u32 = 0x101011;
pub const BG: u32 = 0x171718;
pub const BAR: u32 = 0x222224;
pub const LINE: u32 = 0x303032;
pub const INK: u32 = 0xdddde0;
pub const DIM: u32 = 0xa4a4a6;
pub const BRIGHT: u32 = 0xeeeeee;
pub const ACTIVE: u32 = 0xb39aff;
pub const HOVER: u32 = 0x39393a;
pub const SELECTED: u32 = 0x3c384b;
pub const FOCUS: u32 = 0x665b86;
pub const HIGHLIGHT: u32 = 0x2e2b3b;
pub const FONT: &str = "Atkinson Hyperlegible";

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
    root.font_family(FONT)
        .font_features(FontFeatures::new([(
            FontFeatureTag::expect_valid(*b"tnum"),
            1,
        )]))
        .text_size(px(11.5))
        .line_height(px(14.))
        .text_color(rgb(INK))
        .bg(rgb(BASE))
}
