//! Shared desktop styles. All editable values live in the bundled theme.toml.
//! The process reads optional partial overrides once, before the first frame.
mod schema;

use gpui::{px, rgb, App, Div, FontFeatureTag, FontFeatures, FontWeight, Styled};
pub use schema::*;
use std::{borrow::Cow, env, fs, path::Path, sync::LazyLock};

const DEFAULTS: &str = include_str!("../theme.toml");

pub static THEME: LazyLock<Theme> = LazyLock::new(|| {
    if let Some(path) = env::var_os("AUDIO_TOOLKIT_THEME") {
        let path = Path::new(&path);
        let result = fs::read_to_string(path)
            .map_err(|error| error.to_string())
            .and_then(|text| Theme::with_overrides(&text));
        match result {
            Ok(theme) => return theme,
            Err(error) => eprintln!(
                "Cannot load theme {} ({error}). Using built-in theme.",
                path.display()
            ),
        }
    }
    Theme::with_overrides("").expect("valid bundled theme.toml")
});

impl Theme {
    /// Apply just the named keys. Reject the entire override on any error so the
    /// application never paints with a mix of valid and invalid user settings.
    pub fn with_overrides(text: &str) -> Result<Self, String> {
        let mut defaults = toml::from_str::<toml::Table>(DEFAULTS).expect("bundled theme TOML");
        let overrides = toml::from_str::<toml::Table>(text).map_err(|e| e.to_string())?;
        for (section, values) in overrides {
            let group = defaults
                .get_mut(&section)
                .and_then(toml::Value::as_table_mut)
                .ok_or_else(|| format!("unknown theme section [{section}]"))?;
            let toml::Value::Table(entries) = values else {
                return Err(format!("expected a table for [{section}]"));
            };
            for (key, value) in entries {
                let setting = group
                    .get_mut(&key)
                    .ok_or_else(|| format!("unknown theme setting {section}.{key}"))?;
                if !valid_setting(&section, &key, &value) {
                    return Err(format!("invalid value for {section}.{key}"));
                }
                *setting = value;
            }
        }
        defaults
            .try_into()
            .map_err(|e: toml::de::Error| e.to_string())
    }
}

fn valid_setting(section: &str, key: &str, value: &toml::Value) -> bool {
    let number = || {
        value
            .as_float()
            .or_else(|| value.as_integer().map(|n| n as f64))
    };
    let rgb = |value: &toml::Value| {
        value
            .as_integer()
            .is_some_and(|n| (0..=0xffffff).contains(&n))
    };
    match (section, key) {
        ("font", "family") => value.as_str().is_some_and(|s| !s.trim().is_empty()),
        ("font", "regular_weight" | "bold_weight") => {
            value.as_integer().is_some_and(|n| (1..=1000).contains(&n))
        }
        ("font", _) => number().is_some_and(|n| (1.0..=128.0).contains(&n)),
        ("opacity", _) => number().is_some_and(|n| (0.0..=1.0).contains(&n)),
        ("radius", _) => number().is_some_and(|n| (0.0..=128.0).contains(&n)),
        _ if key.ends_with("_rgba") => value.as_integer().is_some_and(|n| u32::try_from(n).is_ok()),
        _ => value
            .as_array()
            .map_or_else(|| rgb(value), |colors| colors.iter().all(rgb)),
    }
}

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

impl Typography {
    pub fn bold(&self) -> FontWeight {
        FontWeight(self.bold_weight as f32)
    }

    pub fn regular(&self) -> FontWeight {
        FontWeight(self.regular_weight as f32)
    }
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
    root.font_family(THEME.font.family.as_str())
        .font_features(FontFeatures::new([(
            FontFeatureTag::expect_valid(*b"tnum"),
            1,
        )]))
        .font_weight(THEME.font.regular())
        .text_size(px(THEME.font.body))
        .line_height(px(THEME.font.body_line))
        .text_color(rgb(THEME.colors.text))
        .bg(rgb(THEME.colors.base))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_theme_keeps_defaults_and_tints_selection_states() {
        let defaults = Theme::with_overrides("").unwrap();
        let other = Theme::with_overrides(
            "[colors]\naccent=0x44aa88\n[font]\nbody=12.5\n[radius]\npanel=0",
        )
        .unwrap();
        assert_eq!(other.font.body, 12.5);
        assert_eq!(other.radius.panel, 0.);
        assert_eq!(other.colors.panel, defaults.colors.panel);
        assert_eq!(other.plot.spectrogram, defaults.plot.spectrogram);
        assert_ne!(other.colors.focus(), defaults.colors.focus());
        assert_ne!(other.colors.selected(), defaults.colors.selected());
        assert_ne!(other.colors.highlight(), defaults.colors.highlight());
        assert_ne!(
            other.colors.selected_text(),
            defaults.colors.selected_text()
        );
    }

    #[test]
    fn all_bundled_values_are_valid_overrides() {
        Theme::with_overrides(DEFAULTS).unwrap();
    }

    #[test]
    fn invalid_overrides_are_rejected() {
        for text in [
            "[colors]\naccnt=0x333333",
            "[unknown]",
            "[opacity]\nhidden_trace=1.5",
            "[colors]\naccent=0x1000000",
            "[font]\nbody=nan",
            "[font]\nfamily='  '",
            "[radius]\ncontrol=-1",
            "[traces]\ntakes=[1, 2]",
            "[plot]\ncursor_rgba=-1",
        ] {
            assert!(Theme::with_overrides(text).is_err(), "{text}");
        }
    }
}
