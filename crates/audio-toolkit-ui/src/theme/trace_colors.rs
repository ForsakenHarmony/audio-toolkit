//! Pick a distinct trace color once, when a trace is added to the workspace.
use super::Theme;
use color::{Oklab, Oklch, OpaqueColor, Srgb};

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

impl Theme {
    /// Each entry is an existing RGB color and whether its trace is visible.
    /// Hidden traces still reserve space for when the user shows them again.
    pub fn next_trace_color(&self, traces: impl IntoIterator<Item = (u32, bool)>) -> u32 {
        let used: Vec<_> = traces
            .into_iter()
            .map(|(rgb, visible)| {
                // Inflating hidden distances gives visible traces more room.
                let weight = if visible { 1. } else { 1.4 };
                (srgb(rgb).convert::<Oklab>(), weight)
            })
            .collect();

        let background = srgb(self.colors.panel).relative_luminance();
        let min_luminance = self.traces.min_contrast * (background + 0.05) - 0.05;
        // Offset each sweep by the golden angle to avoid a fixed cycle of hues.
        let start = (used.len() as f64 * 137.507764) % 360.;
        let mut best = self.colors.bright;
        let mut best_score = -1.;
        for &lightness in self.traces.generated_lightness {
            for &chroma in self.traces.generated_chroma {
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::THEME;

    #[test]
    fn generated_colors_are_legible_and_separated_from_existing_traces() {
        let palette = &THEME.traces;
        let mut used: Vec<_> = std::iter::once(&palette.live)
            .chain(palette.sequential)
            .chain(palette.categorical)
            .enumerate()
            .map(|(i, &color)| (color, matches!(i, 0 | 3)))
            .collect();
        let background = srgb(THEME.colors.panel).relative_luminance();
        for take in 1..=12 {
            let color = THEME.next_trace_color(used.iter().copied());
            let contrast = (srgb(color).relative_luminance() + 0.05) / (background + 0.05);
            assert!(contrast >= palette.min_contrast);
            let lab = srgb(color).convert::<Oklab>();
            let distance = |rgb| lab.difference(srgb(rgb).convert::<Oklab>());
            let min = used
                .iter()
                .map(|&(rgb, _)| distance(rgb))
                .fold(f32::INFINITY, f32::min);
            assert!(min >= 0.06, "color {take} has nearest distance {min}");
            if take == 2 {
                assert!(distance(palette.sequential[1]) > 0.15);
            }
            used.push((color, true));
        }
    }
}
