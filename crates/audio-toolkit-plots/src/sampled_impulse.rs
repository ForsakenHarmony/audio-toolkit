use audio_toolkit_theme::THEME;
use gpui::{canvas, point, px, rgb, IntoElement, PathBuilder, Styled, TextAlign};

use crate::{
    grid::label,
    impulse::{fade_edges, grid},
};

/// Samples in increasing time order, as (seconds, relative amplitude).
pub struct SampledImpulse {
    pub color: u32,
    pub samples: usize,
    pub sample: Box<dyn Fn(usize) -> (f64, f64)>,
}

impl SampledImpulse {
    // Preserve both polarities of narrow peaks, even when a whole response
    // fits in a single column of a longer sweep's time axis.
    fn columns(
        &self,
        duration_s: f64,
        span: usize,
    ) -> impl Iterator<Item = (usize, f32, f32)> + '_ {
        let mut points = (0..self.samples)
            .map(&self.sample)
            .take_while(move |(time, _)| *time <= duration_s)
            .map(move |(time, value)| {
                (
                    (time / duration_s * span as f64).round() as usize,
                    value as f32,
                )
            })
            .peekable();
        std::iter::from_fn(move || {
            let (x, value) = points.next()?;
            let (mut low, mut high) = (value, value);
            while let Some((_, value)) = points.next_if(|(next, _)| *next == x) {
                low = low.min(value);
                high = high.max(value);
            }
            Some((x, low, high))
        })
    }
}

/// Draw all responses on one time and amplitude scale.
pub fn sampled_impulse(duration_s: f64, traces: Vec<SampledImpulse>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, cx| {
            let zoom = audio_toolkit_theme::interface_scale(window);
            let width = f32::from(bounds.size.width / zoom);
            let height = f32::from(bounds.size.height / zoom);
            if width < 80. || height < 48. {
                return;
            }

            let at = |x, y| bounds.origin + point(px(x), px(y)) * zoom;
            // Leave room for amplitude labels even when a peak arrives at time zero.
            let compact = width < 160.;
            let left = if compact { 36. } else { 56. };
            let span = (width - left - if compact { 8. } else { 28. }).floor();
            let ticks = if compact {
                1
            } else if span < 285. {
                2
            } else if ((duration_s * 1000.).round() as u32).is_multiple_of(5) {
                5
            } else {
                4
            };
            let tick_x = |i| left + span * i as f32 / ticks as f32;
            let mut plot = bounds;
            let short = height < 76.;
            if !short {
                plot.size.height -= px(THEME.font.plot_line) * zoom;
            }
            grid(plot, (0..=ticks).map(tick_x), window);

            // The response is relative to the stimulus and can have gain above unity.
            let curves: Vec<_> = traces
                .iter()
                .map(|trace| trace.columns(duration_s, span as usize).collect::<Vec<_>>())
                .collect();
            let limit = curves
                .iter()
                .flatten()
                .map(|(_, low, high)| low.abs().max(high.abs()))
                .fold(1., f32::max)
                .ceil();
            let plot_height = f32::from(plot.size.height / zoom);
            let y = |value: f32| 30. + (1. - value / limit) * (plot_height - 40.) / 2.;

            for (trace, columns) in traces.iter().zip(curves) {
                let mut path = PathBuilder::stroke(px(1.5) * zoom);
                for (i, (column, low, high)) in columns.into_iter().enumerate() {
                    let x = left + column as f32;
                    if i == 0 {
                        path.move_to(at(x, y(low)));
                    } else {
                        path.line_to(at(x, y(low)));
                    }
                    if high != low {
                        path.line_to(at(x, y(high)));
                    }
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, rgb(trace.color));
                }
            }
            fade_edges(plot, window);

            // In shallow copies, use the whole area below the header for the waveform.
            if short {
                return;
            }
            for tick in 0..=ticks {
                if compact && tick == 0 {
                    continue;
                }
                let seconds = duration_s * tick as f64 / ticks as f64;
                let text = label(window, format!("{seconds:.3} s"), THEME.colors.caption);
                let _ = text.paint(
                    at(
                        if compact {
                            width - 8. - f32::from(text.width / zoom)
                        } else {
                            tick_x(tick) - f32::from(text.width / zoom) / 2.
                        },
                        height - 10. - THEME.font.plot_line / 2.,
                    ),
                    px(THEME.font.plot_line) * zoom,
                    TextAlign::Left,
                    None,
                    window,
                    cx,
                );
            }
            for fraction in [-1., -0.5, 0., 0.5, 1.] {
                let value = fraction * limit;
                if plot_height < 100. && fraction.abs() == 0.5 {
                    continue;
                }
                let text = label(window, format!("{value:.1}"), THEME.colors.caption);
                let _ = text.paint(
                    at(8., y(value) - THEME.font.plot_line / 2.),
                    px(THEME.font.plot_line) * zoom,
                    TextAlign::Left,
                    None,
                    window,
                    cx,
                );
            }
        },
    )
    .size_full()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_rates_share_peak_positions_and_short_tails_stop_early() {
        let response = |rate: usize, samples| SampledImpulse {
            color: 0,
            samples,
            sample: Box::new(move |i| {
                let t = i as f64 / rate as f64;
                let amplitude = if i == rate / 100 {
                    1.
                } else if i == rate / 100 + 1 {
                    -0.5
                } else {
                    0.
                };
                (t, amplitude)
            }),
        };

        let short = response(44_100, 883);
        let long = response(48_000, 2401);
        for trace in [&short, &long] {
            let peaks: Vec<_> = trace
                .columns(0.05, 100)
                .filter(|&(_, low, high)| high > 0. || low < 0.)
                .collect();
            assert_eq!(peaks, [(20, -0.5, 1.)]);
        }
        assert_eq!(short.columns(0.05, 100).last().unwrap().0, 40);
        assert_eq!(long.columns(0.05, 100).last().unwrap().0, 100);
        assert!(short.columns(0.005, 100).all(|(_, _, high)| high == 0.));
    }
}
