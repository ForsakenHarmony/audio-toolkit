use super::{MeasurementWorkspace, View};
use audio_toolkit_analysis::TransferPoint;
use audio_toolkit_plots::{
    cursor_surface, sampled_impulse, FrequencyPlot, ResponseAxis, Sample, Trace,
};
use audio_toolkit_theme::THEME;
use audio_toolkit_tiling::{Rect, Tile};
use gpui::{div, prelude::*, Context, Div};

impl MeasurementWorkspace {
    pub(super) fn magnitude(&self, tile: Tile<View>, rect: Rect, cx: &mut Context<Self>) -> Div {
        let result = self.project.measurement();
        let rate = self.project.selected().map_or_else(
            || self.project.setup.rate_hz(),
            |item| item.recording.config().rate_hz,
        );
        let frequency = FrequencyPlot {
            cursor_hz: self.cursor_hz,
            nyquist_hz: rate as f32 / 2.,
            minor_grid: true,
        };
        let traces = result
            .cloned()
            .into_iter()
            .map(|m| Trace {
                color: self.trace_color(),
                sample: Box::new(move |hz| {
                    magnitude_at(m.transfer_function(), hz).map(|db| Sample {
                        value: db as f32,
                        coherence: None,
                        dashed: false,
                    })
                }),
            })
            .collect();
        let plot = frequency.response(
            ResponseAxis::Magnitude {
                range_db: tile.settings.range_db,
                show_coherence: false,
            },
            traces,
        );

        cursor_surface(
            self.pinned,
            move |x| rect.x_fraction(x.into()),
            cx,
            |this, hz, pinned, cx| {
                this.cursor_hz = hz;
                this.pinned = pinned;
                cx.notify();
            },
        )
        .size_full()
        .when(result.is_some(), |s| {
            s.debug_selector(|| "magnitude".into())
        })
        .child(plot)
    }

    pub(super) fn impulse(&self, tile: Tile<View>) -> Div {
        let result = self.project.measurement().cloned();
        // A sweep with no usable excitation has a recording but no impulse samples.
        let full = self
            .project
            .selected()
            .map_or(self.project.setup.sweep.tail, |item| {
                item.recording.playback().sweep.settings().tail
            })
            .as_secs_f64();
        let duration = tile
            .settings
            .duration_ms
            .map_or(full, |ms| (f64::from(ms) / 1000.).min(full));
        let samples = result.as_ref().map_or(0, |m| {
            m.impulse().partition_point(|p| p.seconds <= duration)
        });
        let plot = sampled_impulse(
            samples,
            duration as f32,
            move |i| result.as_ref().unwrap().impulse()[i].relative_amplitude as f32,
            self.trace_color(),
        );

        div()
            .size_full()
            .when(samples > 0, |s| s.debug_selector(|| "impulse".into()))
            .child(plot)
    }

    pub(super) fn trace_color(&self) -> u32 {
        self.project
            .selected()
            .map_or(THEME.colors.signal, |item| item.color)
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
