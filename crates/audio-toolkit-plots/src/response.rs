use super::{frequency_at, frequency_x, Plot, Series};
use audio_toolkit_ui::theme::THEME;
use gpui::{point, px, rgb, PathBuilder, Window};

#[derive(Clone, Copy)]
pub enum ResponseAxis {
    /// Symmetric vertical range from −range_db to +range_db.
    Magnitude { range_db: f32, show_coherence: bool },
    /// One cycle, beginning at −wrap_degrees.
    Phase { wrap_degrees: f32 },
}

/// A point on a response curve. Coherence is a fraction from zero to one.
pub struct Sample {
    /// Decibels or wrapped degrees according to the response axis.
    pub value: f32,
    pub coherence: Option<f32>,
    pub dashed: bool,
}

pub struct Trace {
    /// 24-bit RGB color.
    pub color: u32,
    /// Sample at a frequency in Hz. Returning None breaks the curve.
    pub sample: Box<dyn Fn(f32) -> Option<Sample>>,
}

impl Series {
    pub(super) fn is_phase(&self) -> bool {
        matches!(self, Self::Response(ResponseAxis::Phase { .. }, _))
    }

    pub(super) fn shows_coherence(&self) -> bool {
        matches!(
            self,
            Self::Response(
                ResponseAxis::Magnitude {
                    show_coherence: true,
                    ..
                },
                _
            )
        )
    }
}

impl Plot {
    fn response_y(&self, axis: ResponseAxis, value: f32) -> f32 {
        let fraction = match axis {
            ResponseAxis::Magnitude { range_db, .. } => (value / range_db + 1.) / 2.,
            ResponseAxis::Phase { wrap_degrees } => (value + wrap_degrees) / 360.,
        };
        self.bottom - fraction * (self.bottom - self.top)
    }

    pub(super) fn draw_traces(
        &self,
        window: &mut Window,
        axis: ResponseAxis,
        traces: &[Trace],
    ) -> Vec<(f32, u32)> {
        let Some((primary, others)) = traces.split_first() else {
            return Vec::new();
        };
        if self.series.shows_coherence() {
            self.curve(
                window,
                primary,
                THEME.plot.coherence,
                1.1,
                false,
                |sample| {
                    sample
                        .coherence
                        .map(|v| (self.bottom - v * (self.bottom - self.top), false))
                },
            );
        }
        let mut dots = Vec::with_capacity(traces.len());
        let phase = matches!(axis, ResponseAxis::Phase { .. });
        for (trace, weight) in others.iter().map(|t| (t, 1.35)).chain([(primary, 1.8)]) {
            self.curve(window, trace, trace.color, weight, phase, |sample| {
                Some((self.response_y(axis, sample.value), sample.dashed))
            });
            if let Some(sample) = (trace.sample)(self.scale.cursor_hz) {
                dots.push((self.response_y(axis, sample.value), trace.color));
            }
        }
        dots
    }

    fn curve(
        &self,
        window: &mut Window,
        trace: &Trace,
        color: u32,
        weight: f32,
        phase: bool,
        project: impl Fn(Sample) -> Option<(f32, bool)>,
    ) {
        let mut path = PathBuilder::stroke(px(weight));
        let mut continuation = PathBuilder::stroke(px(weight));
        let mut wrapped = false;
        let at = |x, y| self.bounds.origin + point(px(x), px(y));
        let period = self.bottom - self.top;
        let mut previous: Option<f32> = None;
        let steps = (self.width * frequency_x(self.scale.nyquist_hz).min(1.) * 2.) as usize;
        for i in 0..=steps {
            let x = i as f32 * 0.5;
            let hz = frequency_at(x / self.width);
            let Some((y, dashed)) = (trace.sample)(hz).and_then(&project) else {
                previous = None;
                continue;
            };
            // Anchor the dash gaps to x, independent of slope and the start of the dip.
            let gap = dashed && (20.0..=20_000.0).contains(&hz) && (x - 0.5) % 4. >= 2.;
            let Some(prev) = previous.replace(y).filter(|_| !gap) else {
                path.move_to(at(x, y));
                continue;
            };
            if phase && (y - prev).abs() > period / 2. {
                // Continue on either side of the wrap without connecting the two edges.
                let shift = (y - prev).signum() * period;
                path.line_to(at(x, y - shift));
                path.move_to(at(x - 0.5, prev + shift));
            } else if phase {
                // Only repeat the portions visible in the opposite edge's fade.
                let shift = if y.min(prev) < self.top + self.overlap {
                    period
                } else if y.max(prev) > self.bottom - self.overlap {
                    -period
                } else {
                    0.
                };
                if shift != 0. {
                    continuation.move_to(at(x - 0.5, prev + shift));
                    continuation.line_to(at(x, y + shift));
                    wrapped = true;
                }
            }
            path.line_to(at(x, y));
        }
        for curve in std::iter::once(path).chain(wrapped.then_some(continuation)) {
            if let Ok(path) = curve.build() {
                window.paint_path(path, rgb(color));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FrequencyPlot;
    use gpui::{size, Bounds};

    #[test]
    fn cursor_dots_follow_the_html_reference_geometry() {
        // The prototype's 1440 × 900 capture, in pane-local logical pixels.
        for (axis, height, samples) in [
            (
                ResponseAxis::Magnitude {
                    range_db: 18.,
                    show_coherence: false,
                },
                316.,
                [(1.62989, 155.504), (0.26636, 165.958)],
            ),
            (
                ResponseAxis::Phase { wrap_degrees: 180. },
                256.,
                [(-38.52475, 159.189), (-49.99818, 165.499)],
            ),
        ] {
            let bounds = Bounds::new(point(px(0.), px(0.)), size(px(884.), px(height)));
            let scale = FrequencyPlot {
                cursor_hz: 1600.,
                nyquist_hz: 24_000.,
                minor_grid: true,
            };
            let plot = Plot::new(scale, Series::Response(axis, vec![]), bounds);
            assert!((plot.cursor - 551.275).abs() < 0.01);
            for (value, y) in samples {
                assert!((plot.response_y(axis, value) - y).abs() < 0.01);
            }
        }
    }
}
