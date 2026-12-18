//! Adapt the current comparison to the shared plot components.
mod rta;

use crate::comparison::{Comparison, NYQUIST_HZ};
use crate::demo::{ANGLES, LISTENING, TRACES};
use audio_toolkit_plots::{FrequencyPlot, ImpulsePlot, ImpulseTrace, ResponseAxis, Sample, Trace};
use audio_toolkit_ui::theme::THEME;
use gpui::IntoElement;
use std::rc::Rc;

pub(crate) use rta::rta_plot;

/// Keep the same trace color in the project tree, inspector, legend and plots.
pub(crate) fn trace_color(id: usize) -> u32 {
    let palette = &THEME.traces;
    match id {
        0 => palette.live,
        id if ANGLES.contains(&id) => palette.angles[id - ANGLES.start],
        id if LISTENING.contains(&id) => palette.listening[id - LISTENING.start],
        _ => palette.takes[(id - TRACES.len()) % palette.takes.len()],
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
    data: Rc<Comparison>,
    back: f32,
    span: f32,
    stopped: bool,
) -> impl IntoElement {
    frequency_plot(&data).history(back, span, stopped)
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
