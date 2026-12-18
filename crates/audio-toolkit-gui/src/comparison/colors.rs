use super::{Comparison, TraceSource};
use crate::demo::{ANGLES, LISTENING};
use audio_toolkit_ui::theme::{TraceColors, THEME};
use std::collections::HashSet;

impl Comparison {
    pub fn trace_color(&self, id: usize) -> u32 {
        match TraceSource::from(id) {
            TraceSource::Live => THEME.traces.live,
            TraceSource::Seeded(row) => seeded_color(row, &THEME.traces),
            TraceSource::Take(index) => self.saved[index].color,
        }
    }

    pub(super) fn next_take_color(&self) -> u32 {
        let visible: HashSet<_> = self.visible().collect();
        let existing =
            (0..self.saved_ids().end).map(|id| (self.trace_color(id), visible.contains(&id)));
        THEME.next_trace_color(existing)
    }
}

fn seeded_color(row: usize, palette: &TraceColors) -> u32 {
    let (colors, index) = if ANGLES.contains(&row) {
        // Spread the angle sweep across the entire ramp, whatever its length.
        let step = (row - ANGLES.start) * palette.sequential.len().saturating_sub(1);
        (
            palette.sequential,
            step / ANGLES.len().saturating_sub(1).max(1),
        )
    } else {
        (palette.categorical, row - LISTENING.start)
    };
    if colors.is_empty() {
        palette.live
    } else {
        colors[index % colors.len()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trace_groups_can_outgrow_the_theme_palettes() {
        let palette = TraceColors {
            sequential: &[2, 3],
            categorical: &[4],
            ..THEME.traces
        };
        assert_eq!(seeded_color(ANGLES.start, &palette), 2);
        assert_eq!(seeded_color(ANGLES.end - 1, &palette), 3);
        assert_eq!(seeded_color(LISTENING.end - 1, &palette), 4);
    }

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
}
