//! Adapt the current comparison to the shared plot components.
mod rta;

use crate::comparison::{Comparison, NYQUIST_HZ, RELATIVE_IMPULSE_MS};
use audio_toolkit_plots::{
    FrequencyPlot, ImpulseAxis, ImpulsePlot, ImpulseTrace, ResponseAxis, Sample, Trace,
};
use gpui::IntoElement;
use std::rc::Rc;

pub(crate) use rta::rta_plot;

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
                color: data.trace_color(id),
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
            range_db: tile.settings.range,
            show_coherence: tile
                .settings
                .coherence
                .unwrap_or(data.display.coherence_overlay),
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
            color: data.trace_color(id),
            arrival_ms: source.arrival,
            delay_ms: source.delay,
            sample: Box::new(move |t| crate::demo::impulse(angle, t)),
        }
    };
    let duration = data.impulse_duration(duration);
    let (axis, ticks_ms) = match duration {
        None => (
            ImpulseAxis {
                start: RELATIVE_IMPULSE_MS.start,
                span: RELATIVE_IMPULSE_MS.end - RELATIVE_IMPULSE_MS.start,
                reference: 0.,
                relative: true,
            },
            vec![0., 2., 4., 6.],
        ),
        Some(ms) => {
            let span = f32::from(ms.max(1));
            let axis = ImpulseAxis {
                start: 0.,
                span,
                reference: data.trace(data.a()).delay,
                relative: false,
            };
            (axis, (1..=4).map(|i| span * i as f32 / 4.).collect())
        }
    };
    ImpulsePlot {
        primary: trace(data.a()),
        secondary: data.b().map(trace),
        axis,
        ticks_ms,
        window_ms: [-0.8, 4.],
        width,
    }
}
