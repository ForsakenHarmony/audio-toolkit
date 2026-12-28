use super::{MeasurementWorkspace, View};
use audio_toolkit_analysis::TransferPoint;
use audio_toolkit_plots::{
    cursor_surface, sampled_impulse, FrequencyPlot, ResponseAxis, Sample, SampledImpulse, Trace,
};
use audio_toolkit_tiling::Tile;
use gpui::{div, prelude::*, Context, Div};

impl MeasurementWorkspace {
    pub(super) fn magnitude(&self, tile: Tile<View>, cx: &mut Context<Self>) -> Div {
        let rate = self
            .project
            .visible()
            .map(|(_, _, m)| m.source().config().rate_hz)
            .max()
            .unwrap_or_else(|| self.project.setup().rate_hz);
        let frequency = FrequencyPlot {
            cursor_hz: self.cursor_hz,
            nyquist_hz: rate.max(1) as f32 / 2.,
            minor_grid: true,
        };
        let traces: Vec<_> = self
            .project
            .visible()
            .map(|(_, color, m)| {
                let m = m.clone();
                Trace {
                    color,
                    sample: Box::new(move |hz| {
                        magnitude_at(m.transfer_function(), hz).map(|db| Sample {
                            value: db as f32,
                            coherence: None,
                            dashed: false,
                        })
                    }),
                }
            })
            .collect();
        let has_traces = !traces.is_empty();
        let plot = frequency.response(
            ResponseAxis::Magnitude {
                range_db: tile.settings.range_db,
                show_coherence: false,
            },
            traces,
        );

        cursor_surface(self.pinned, cx, |this, hz, pinned, cx| {
            this.cursor_hz = hz;
            this.pinned = pinned;
            cx.notify();
        })
        .size_full()
        .when(has_traces, |s| s.debug_selector(|| "magnitude".into()))
        .child(plot)
    }

    pub(super) fn impulse(&self, tile: Tile<View>) -> Div {
        let full = self
            .project
            .visible()
            .filter_map(|(_, _, m)| m.impulse().last().map(|point| point.seconds))
            .reduce(f64::max)
            .unwrap_or(self.project.setup().sweep.tail.as_secs_f64());
        let duration = tile
            .settings
            .duration_ms
            .map_or(full, |ms| (f64::from(ms) / 1000.).min(full));
        let traces: Vec<_> = self
            .project
            .visible()
            .map(|(_, color, m)| {
                let m = m.clone();
                SampledImpulse {
                    color,
                    samples: m.impulse().len(),
                    sample: Box::new(move |i| {
                        let p = &m.impulse()[i];
                        (p.seconds, p.relative_amplitude)
                    }),
                }
            })
            .collect();

        div()
            .size_full()
            .when(!traces.is_empty(), |s| {
                s.debug_selector(|| "impulse".into())
            })
            .child(sampled_impulse(duration, traces))
    }
}

pub(super) fn magnitude_at(points: &[TransferPoint], hz: f32) -> Option<f64> {
    let hz = f64::from(hz);
    if hz < points.first()?.hz {
        return None;
    }
    let index = points.partition_point(|p| p.hz < hz);
    let upper = points.get(index)?;
    let lower = &points[index.saturating_sub(1)];
    let point = if hz - lower.hz < upper.hz - hz {
        lower
    } else {
        upper
    };
    point.magnitude_db().filter(|db| db.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;
    use audio_toolkit_analysis::TransferEstimate::{Measured, NoExcitation, WeakExcitation};

    #[test]
    fn cursor_uses_the_nearest_native_bin_only_inside_each_response() {
        let bin = |hz, gain: f64| TransferPoint {
            hz,
            estimate: Measured(gain.into()),
        };
        let a = [bin(100., 1.), bin(102., 0.1)];
        let b = [bin(101., 0.01), bin(104., 1.)];

        let unity = Some(0.);
        let low = a[1].magnitude_db();
        let lower = b[0].magnitude_db();
        for (hz, first, second) in [
            (100., unity, None),
            (101.75, low, lower),
            (102., low, lower),
            (102.25, None, lower),
            (104., None, unity),
            (104.25, None, None),
        ] {
            assert_eq!(magnitude_at(&a, hz), first, "first response at {hz} Hz");
            assert_eq!(magnitude_at(&b, hz), second, "second response at {hz} Hz");
        }
    }

    #[test]
    fn magnitude_leaves_gaps_for_unreliable_bins_and_silence() {
        let bin = |hz, estimate| TransferPoint { hz, estimate };
        let points = [
            bin(100., Measured(0.5_f64.into())),
            bin(101., WeakExcitation(0.5_f64.into())),
            bin(102., NoExcitation),
            bin(103., Measured(0_f64.into())),
            bin(104., Measured(1_f64.into())),
        ];

        let half_gain_db = -20. * std::f64::consts::LOG10_2;
        assert!((magnitude_at(&points, 100.).unwrap() - half_gain_db).abs() < 1e-10);
        for hz in [100.9, 102., 103.] {
            assert!(magnitude_at(&points, hz).is_none());
        }
        assert_eq!(magnitude_at(&points, 104.), Some(0.));
    }
}
