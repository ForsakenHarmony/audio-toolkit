use audio_toolkit_theme::THEME;
use gpui::{canvas, point, px, rgb, IntoElement, PathBuilder, Styled, TextAlign};

use crate::{
    grid::label,
    impulse::{fade_edges, grid},
};

/// Equally spaced relative amplitudes starting at zero seconds, without a time window.
pub fn sampled_impulse(
    samples: usize,
    duration_s: f32,
    amplitude: impl Fn(usize) -> f32 + 'static,
    color: u32,
) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, cx| {
            let width = f32::from(bounds.size.width);
            let height = f32::from(bounds.size.height);
            if width < 160. || height < 76. {
                return;
            }

            let at = |x, y| bounds.origin + point(px(x), px(y));
            // Leave room for amplitude labels even when a peak arrives at time zero.
            let left = 56.;
            let span = width - left - 28.;
            let ticks = if span < 285. {
                2
            } else if ((duration_s * 1000.).round() as u32).is_multiple_of(5) {
                5
            } else {
                4
            };
            let tick_x = |i| left + span * i as f32 / ticks as f32;
            let mut plot = bounds;
            plot.size.height -= px(THEME.font.plot_line);
            grid(plot, (0..=ticks).map(tick_x), window);

            // The response is relative to the stimulus and can have gain above unity.
            let limit = (0..samples)
                .map(&amplitude)
                .map(f32::abs)
                .fold(1., f32::max)
                .ceil();
            let plot_height = f32::from(plot.size.height);
            let y = |value: f32| 30. + (1. - value / limit) * (plot_height - 40.) / 2.;

            if samples >= 2 {
                // Preserve narrow peaks of either polarity when many samples land in one column.
                let mut path = PathBuilder::stroke(px(1.5));
                let columns = samples.min(span as usize);
                path.move_to(at(left, y(amplitude(0))));
                for i in 0..columns {
                    let range = i * samples / columns..(i + 1) * samples / columns;
                    let (low, high) = range
                        .map(&amplitude)
                        .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), v| {
                            (low.min(v), high.max(v))
                        });
                    let x = left + span * i as f32 / (columns - 1) as f32;
                    path.line_to(at(x, y(low)));
                    if high != low {
                        path.line_to(at(x, y(high)));
                    }
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, rgb(color));
                }
            }
            fade_edges(plot, window);

            for tick in 0..=ticks {
                let seconds = duration_s * tick as f32 / ticks as f32;
                let text = label(window, format!("{seconds:.3} s"), THEME.colors.caption);
                let _ = text.paint(
                    at(
                        tick_x(tick) - f32::from(text.width) / 2.,
                        height - 10. - THEME.font.plot_line / 2.,
                    ),
                    px(THEME.font.plot_line),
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
                    px(THEME.font.plot_line),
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
