use audio_toolkit_theme::THEME;
use gpui::{canvas, fill, point, prelude::*, px, rgb, size, Bounds};
use std::rc::Rc;

#[derive(Default)]
struct Bin {
    peak: f32,
    energy: f64,
    count: usize,
}

/// Cache the input envelope once for the thumbnail and expanded preview.
#[derive(Clone)]
pub(super) struct Waveform {
    bins: Rc<[Bin]>,
    peak: f32,
}

impl Waveform {
    pub fn new(samples: &[f32]) -> Self {
        let bins: Rc<[_]> = samples
            .chunks(samples.len().div_ceil(256).max(1))
            .map(|chunk| {
                let mut bin = Bin::default();
                for &sample in chunk.iter().filter(|s| s.is_finite()) {
                    bin.peak = bin.peak.max(sample.abs());
                    bin.energy += f64::from(sample).powi(2);
                    bin.count += 1;
                }
                bin
            })
            .collect();
        let peak = bins.iter().map(|bin| bin.peak).fold(0., f32::max);
        Self {
            bins,
            peak: if peak == 0. { 1. } else { peak },
        }
    }

    pub fn plot(self) -> impl IntoElement {
        canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                let width = f32::from(bounds.size.width) as usize;
                let scale = bounds.size.height * 0.40;
                for x in 0..width {
                    let start = x * self.bins.len() / width;
                    let end = ((x + 1) * self.bins.len()).div_ceil(width);
                    let mut column = Bin::default();
                    for bin in &self.bins[start..end] {
                        column.peak = column.peak.max(bin.peak);
                        column.energy += bin.energy;
                        column.count += bin.count;
                    }
                    if column.count == 0 {
                        continue;
                    }
                    let rms = (column.energy / column.count as f64).sqrt() as f32;
                    for (level, color) in
                        [(column.peak, THEME.colors.faint), (rms, THEME.colors.muted)]
                    {
                        let half = (scale * (level / self.peak)).max(px(0.5));
                        let origin = point(bounds.left() + px(x as f32), bounds.center().y - half);
                        let bar = size(px(1.), half * 2.);
                        window.paint_quad(fill(Bounds::new(origin, bar), rgb(color)));
                    }
                }
            },
        )
        .size_full()
    }
}
