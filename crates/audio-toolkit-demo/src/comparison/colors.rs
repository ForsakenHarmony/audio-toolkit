use super::{Comparison, TraceSource};
use crate::demo::{ANGLES, LISTENING, TRACES};
use audio_toolkit_theme::{
    palette::{distinct_color, sweep_color},
    THEME,
};
use std::{collections::HashSet, sync::LazyLock};

// Seed the demo once. Sampling by angle preserves spacing for irregular sweeps.
static PROJECT_COLORS: LazyLock<Vec<u32>> = LazyLock::new(|| {
    let mut colors = vec![THEME.colors.signal];
    let sweep = &TRACES[ANGLES];
    let start = sweep[0].angle;
    let span = (sweep[sweep.len() - 1].angle - start).max(f32::EPSILON);
    colors.extend(
        sweep
            .iter()
            .map(|trace| sweep_color((trace.angle - start) / span)),
    );
    for _ in LISTENING {
        colors.push(distinct_color(colors.iter().map(|&color| (color, true))));
    }
    colors
});

impl Comparison {
    pub fn trace_color(&self, id: usize) -> u32 {
        match TraceSource::from(id) {
            TraceSource::Live | TraceSource::Seeded(_) => PROJECT_COLORS[id],
            TraceSource::Take(index) => self.saved[index].color,
        }
    }

    pub(super) fn next_take_color(&self) -> u32 {
        let visible: HashSet<_> = self.visible().collect();
        let existing =
            (0..self.saved_ids().end).map(|id| (self.trace_color(id), visible.contains(&id)));
        distinct_color(existing)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_keep_their_colors_through_selection_and_later_captures() {
        let mut c = Comparison::default();
        let mut original = Vec::new();
        for _ in 0..12 {
            c.capture();
            original.push(c.trace_color(c.a()));
            c.solo();
        }
        c.show_all();
        c.choose(ANGLES.start + 1, true);
        assert_eq!(
            original.iter().collect::<HashSet<_>>().len(),
            original.len()
        );
        assert!(c.saved_ids().map(|id| c.trace_color(id)).eq(original));
    }

    #[test]
    fn generated_colors_are_legible_and_separated_from_existing_traces() {
        use color::{Oklab, OpaqueColor, Srgb};

        let srgb = |rgb: u32| {
            let [_, r, g, b] = rgb.to_be_bytes();
            OpaqueColor::<Srgb>::from_rgb8(r, g, b)
        };
        let background = srgb(THEME.colors.panel).relative_luminance();
        let mut comparison = Comparison::default();
        for _ in 0..12 {
            comparison.capture();
        }
        let lab = |id| srgb(comparison.trace_color(id)).convert::<Oklab>();
        for id in 0..comparison.saved_ids().end {
            assert!(
                (srgb(comparison.trace_color(id)).relative_luminance() + 0.05)
                    / (background + 0.05)
                    >= 6.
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
