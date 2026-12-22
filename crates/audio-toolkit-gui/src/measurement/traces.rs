use super::{MeasurementWorkspace, View};
use audio_toolkit_measurement::TransferPoint;
use audio_toolkit_plots::{
    cursor_surface, sampled_impulse, FrequencyPlot, ResponseAxis, Sample, Trace,
};
use audio_toolkit_theme::THEME;
use audio_toolkit_tiling::{Rect, Tile};
use audio_toolkit_ui::caption_row;
use gpui::{div, prelude::*, px, Context, Div};

impl MeasurementWorkspace {
    pub(super) fn magnitude(&self, tile: Tile<View>, rect: Rect, cx: &mut Context<Self>) -> Div {
        let result = self.project.latest.as_ref();
        let rate = result.map_or_else(
            || self.project.setup.rate_hz(),
            |m| m.source().config().rate_hz,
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
                color: THEME.colors.signal,
                sample: Box::new(move |hz| magnitude_at(m.transfer_function(), hz)),
            })
            .collect();
        let plot = frequency.response(
            ResponseAxis::Magnitude {
                range_db: tile.settings.range_db,
                show_coherence: false,
            },
            traces,
        );

        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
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
                .flex_1()
                .min_h_0()
                .when(result.is_some(), |s| {
                    s.debug_selector(|| "magnitude".into())
                })
                .child(plot),
            )
            .child(self.caption(
                "previous-magnitude",
                "dB relative to the digital stimulus · Level uncalibrated",
            ))
    }

    pub(super) fn impulse(&self, tile: Tile<View>) -> Div {
        let result = self.project.latest.clone();
        // A sweep with no usable excitation has a recording but no impulse samples.
        let full = result
            .as_ref()
            .map_or(self.project.setup.sweep.tail, |m| {
                m.source().playback().sweep.settings().tail
            })
            .as_secs_f32();
        let duration = tile
            .settings
            .duration_ms
            .map_or(full, |ms| (ms as f32 / 1000.).min(full));
        let samples = result.as_ref().map_or(0, |m| {
            m.impulse().partition_point(|p| p.seconds <= duration)
        });
        let plot = sampled_impulse(
            samples,
            duration,
            move |i| result.as_ref().unwrap().impulse()[i].relative_amplitude,
            THEME.colors.signal,
        );

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .when(samples > 0, |s| s.debug_selector(|| "impulse".into()))
                    .child(plot),
            )
            .child(self.caption(
                "previous-impulse",
                "Relative amplitude · Timing uncalibrated · Device latency can affect timing",
            ))
    }

    fn caption(&self, selector: &'static str, text: &'static str) -> Div {
        caption_row()
            .mx(px(8.))
            .mb(px(3.))
            .justify_start()
            .when(self.project.showing_previous(), |row| {
                row.child(
                    div()
                        .flex_none()
                        .debug_selector(move || selector.into())
                        .text_color(gpui::rgb(THEME.colors.text))
                        .child("Last successful sweep ·"),
                )
            })
            .child(div().min_w_0().truncate().child(text))
    }
}

pub(super) fn magnitude_at(points: &[TransferPoint], hz: f32) -> Option<Sample> {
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
    let value = point.magnitude_db()?;
    if !value.is_finite() {
        return None;
    }
    Some(Sample {
        value,
        coherence: None,
        dashed: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use audio_toolkit_measurement::TransferEstimate::{Measured, NoExcitation, WeakExcitation};

    #[test]
    fn magnitude_leaves_gaps_for_unreliable_bins_and_silence() {
        let bin = |hz, estimate| TransferPoint { hz, estimate };
        let points = [
            bin(100., Measured(0.5_f32.into())),
            bin(101., WeakExcitation(0.5_f32.into())),
            bin(102., NoExcitation),
            bin(103., Measured(0_f32.into())),
            bin(104., Measured(1_f32.into())),
        ];

        assert!((magnitude_at(&points, 100.).unwrap().value + 6.0206).abs() < 0.001);
        for hz in [100.9, 102., 103.] {
            assert!(magnitude_at(&points, hz).is_none());
        }
        assert_eq!(magnitude_at(&points, 104.).unwrap().value, 0.);
    }
}
