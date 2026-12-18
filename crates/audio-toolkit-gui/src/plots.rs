//! Adapt the current comparison to the shared plot components.
mod rta;

use crate::comparison::{Comparison, NYQUIST_HZ};
use crate::demo::{TraceSource, ANGLES, LISTENING};
use audio_toolkit_plots::{FrequencyPlot, ImpulsePlot, ImpulseTrace, ResponseAxis, Sample, Trace};
use audio_toolkit_ui::theme::{TraceColors, THEME};
use gpui::IntoElement;
use std::rc::Rc;

pub(crate) use rta::rta_plot;

/// Keep the same trace color in the project tree, inspector, legend and plots.
pub(crate) fn trace_color(id: usize) -> u32 {
    color_for(TraceSource::from(id), &THEME.traces)
}

fn color_for(source: TraceSource, palette: &TraceColors) -> u32 {
    let (colors, index) = match source {
        TraceSource::Live => return palette.live,
        TraceSource::Seeded(row) if ANGLES.contains(&row) => {
            // Spread the angle sweep across the entire ramp, whatever its length.
            let step = (row - ANGLES.start) * palette.sequential.len().saturating_sub(1);
            (
                palette.sequential,
                step / ANGLES.len().saturating_sub(1).max(1),
            )
        }
        TraceSource::Seeded(row) => (palette.categorical, row - LISTENING.start),
        TraceSource::Take(index) => (palette.alternate, index),
    };
    if colors.is_empty() {
        palette.live
    } else {
        colors[index % colors.len()]
    }
}

fn frequency_plot(data: &Comparison) -> FrequencyPlot {
    FrequencyPlot {
        cursor_hz: data.cursor_hz,
        nyquist_hz: NYQUIST_HZ,
        minor_grid: data.display.minor_grid,
    }
}

fn response(data: &Rc<Comparison>, axis: ResponseAxis) -> impl IntoElement {
    // Comparison provides A first, then B, followed by any other visible traces.
    let traces = data
        .visible()
        .map(|id| {
            let data = Rc::clone(data);
            Trace {
                color: trace_color(id),
                sample: Box::new(move |hz| {
                    let reading = match axis {
                        ResponseAxis::Phase { wrap_degrees } => {
                            data.reading_wrapped(id, hz, wrap_degrees)
                        }
                        _ => data.reading(id, hz),
                    }?;
                    Some(Sample {
                        value: match axis {
                            ResponseAxis::Magnitude { .. } => reading.db,
                            ResponseAxis::Phase { .. } => reading.phase,
                        },
                        coherence: Some(reading.coherence),
                        dashed: reading.low(),
                    })
                }),
            }
        })
        .collect();
    frequency_plot(data).response(axis, traces)
}

pub(crate) fn magnitude_plot(data: Rc<Comparison>, tile: crate::layout::Tile) -> impl IntoElement {
    response(
        &data,
        ResponseAxis::Magnitude {
            range_db: tile.range,
            show_coherence: tile.coherence.unwrap_or(data.display.coherence_overlay),
        },
    )
}

pub(crate) fn phase_plot(data: Rc<Comparison>, wrap_degrees: f32) -> impl IntoElement {
    response(&data, ResponseAxis::Phase { wrap_degrees })
}

pub(crate) fn history_axes(
    data: &Comparison,
    history: &crate::history::History,
    stopped: bool,
) -> impl IntoElement {
    frequency_plot(data).history(history.back, history.span, stopped)
}

pub(crate) fn impulse_plot(data: &Comparison, width: f32, duration: Option<u8>) -> ImpulsePlot {
    let trace = |id| {
        let source = data.trace(id);
        let angle = source.angle;
        ImpulseTrace {
            color: trace_color(id),
            arrival_ms: source.arrival,
            delay_ms: source.delay,
            sample: Box::new(move |t| crate::demo::impulse(angle, t)),
        }
    };
    ImpulsePlot {
        primary: trace(data.a()),
        secondary: data.b().map(trace),
        duration_ms: data.impulse_duration(duration),
        width,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trace_groups_can_outgrow_the_theme_palettes() {
        let palette = TraceColors {
            live: 1,
            sequential: &[2, 3],
            categorical: &[4],
            alternate: &[5, 6],
        };
        let row_color = |row: usize| color_for(row.into(), &palette);
        assert_eq!(row_color(0), 1);
        assert_eq!(row_color(ANGLES.start), 2);
        assert_eq!(row_color(ANGLES.end - 1), 3);
        assert_eq!(row_color(LISTENING.end - 1), 4);
        assert_eq!(row_color(LISTENING.end), 5);
        assert_eq!(row_color(LISTENING.end + 1), 6);
        assert_eq!(row_color(LISTENING.end + 2), 5);
    }
}
