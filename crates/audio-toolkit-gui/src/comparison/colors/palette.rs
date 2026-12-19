//! Generate ordered and independent trace colors in the same OKLCH range.
use audio_toolkit_ui::theme::THEME;
use color::{Oklab, Oklch, OpaqueColor, Srgb};

const MIN_CONTRAST: f32 = 6.;
const LIGHTNESS: (f32, f32) = (0.70, 0.86);
const CHROMA: (f32, f32) = (0.10, 0.15);

fn srgb(color: u32) -> OpaqueColor<Srgb> {
    let [_, r, g, b] = color.to_be_bytes();
    OpaqueColor::from_rgb8(r, g, b)
}

fn candidate(lightness: f32, chroma: f32, hue: f32, min_luminance: f32) -> Option<u32> {
    let rgb = OpaqueColor::<Oklch>::new([lightness, chroma, hue]).convert::<Srgb>();
    if !rgb.components.iter().all(|v| (0.0..=1.0).contains(v)) {
        return None;
    }
    // Measure the quantized color actually painted by GPUI.
    let [r, g, b, _] = rgb.to_rgba8().to_u8_array();
    let color = u32::from_be_bytes([0, r, g, b]);
    (srgb(color).relative_luminance() >= min_luminance).then_some(color)
}

fn trace_luminance_floor() -> f32 {
    let background = srgb(THEME.colors.panel).relative_luminance();
    MIN_CONTRAST * (background + 0.05) - 0.05
}

/// Keep the sweep in a quarter of the hue circle near the accent.
/// On-axis is lightest. The far end stays clear of the cyan live signal.
pub(super) fn sweep_color(position: f32) -> u32 {
    let t = position.clamp(0., 1.);
    let (dark, light) = LIGHTNESS;
    let lightness = light + (dark - light) * t;
    let accent = srgb(THEME.colors.accent).convert::<Oklch>().components[2];
    let hue = accent + 60. - 90. * t;
    let floor = trace_luminance_floor();

    // Reduce chroma first to keep the lightness and hue in the sRGB gamut.
    (0..=16)
        .rev()
        .find_map(|step| candidate(lightness, CHROMA.1 * step as f32 / 16., hue, floor))
        .unwrap_or(THEME.colors.bright)
}

/// Each entry is an existing RGB color and whether its trace is visible.
/// Hidden traces still reserve space for when the user shows them again.
pub(super) fn distinct_color(traces: impl IntoIterator<Item = (u32, bool)>) -> u32 {
    let used: Vec<_> = traces
        .into_iter()
        .map(|(rgb, visible)| {
            // Inflating hidden distances gives visible traces more room.
            let weight = if visible { 1. } else { 1.4 };
            (srgb(rgb).convert::<Oklab>(), weight)
        })
        .collect();

    let min_luminance = trace_luminance_floor();
    // Offset each sweep by the golden angle to avoid a fixed cycle of hues.
    let start = (used.len() as f64 * 137.507764) % 360.;
    let mut best = THEME.colors.bright;
    let mut best_score = -1.;
    let (low, high) = LIGHTNESS;
    for lightness in [low, (low + high) / 2., high] {
        for chroma in [CHROMA.0, CHROMA.1] {
            for step in (0..360).step_by(10) {
                let hue = (start + f64::from(step)) as f32;
                let Some(color) = candidate(lightness, chroma, hue, min_luminance) else {
                    continue;
                };
                let lab = srgb(color).convert::<Oklab>();
                let score = used
                    .iter()
                    .map(|(other, weight)| lab.difference(*other) * weight)
                    .fold(f32::INFINITY, f32::min);
                if score > best_score {
                    best_score = score;
                    best = color;
                }
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ramp_is_ordered_and_legible_between_stops() {
        let mut previous = 1.;
        for step in 0..=36 {
            let color = srgb(sweep_color(step as f32 / 36.));
            assert!(color.relative_luminance() >= trace_luminance_floor());
            let lightness = color.convert::<Oklab>().components[0];
            assert!(lightness < previous);
            previous = lightness;
        }
    }

    #[test]
    fn generated_colors_are_legible_and_separated_from_existing_traces() {
        use crate::{comparison::Comparison, demo::ANGLES};
        let mut comparison = Comparison::default();
        for _ in 0..12 {
            comparison.capture();
        }
        let lab = |id| srgb(comparison.trace_color(id)).convert::<Oklab>();
        for id in 0..comparison.saved_ids().end {
            assert!(
                srgb(comparison.trace_color(id)).relative_luminance() >= trace_luminance_floor()
            );
            if ANGLES.contains(&id) {
                continue;
            }
            for other in 0..id {
                assert!(
                    lab(id).difference(lab(other)) >= 0.06,
                    "{id} too close to {other}"
                );
            }
        }
        let second_take = comparison.saved_ids().start + 1;
        assert!(lab(second_take).difference(lab(ANGLES.start + 1)) > 0.15);
    }
}
