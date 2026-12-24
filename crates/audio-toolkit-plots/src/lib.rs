//! Frequency and impulse plots for GPUI.
//! Callers supply display data. Plotting never queries a project or a live source.

mod cursor;
mod fade;
mod frequency;
mod grid;
mod impulse;
mod response;
mod sampled_impulse;

use audio_toolkit_theme::THEME;
use gpui::{
    canvas, fill, point, px, rgb, rgba, size, App, Bounds, ContentMask, IntoElement, LineJoin,
    PathBuilder, PathStyle, Pixels, StrokeOptions, Styled, TextAlign, Window,
};

pub use cursor::cursor_surface;
use fade::Edge;
pub use frequency::{format_hz, frequency_at, frequency_x};
use grid::label;
pub use impulse::{ImpulseAxis, ImpulsePlot, ImpulseTrace};
pub use response::{ResponseAxis, Sample, Trace};
pub use sampled_impulse::{sampled_impulse, SampledImpulse};

/// GPUI snaps quad edges independently. Snap a grid line or cursor dash
/// around its center so a subpixel width cannot round down to nothing.
fn hairline(window: &Window, mut bounds: Bounds<Pixels>) -> Bounds<Pixels> {
    let thickness = window
        .pixel_snap(px(1.))
        .max(px(1.) / window.scale_factor());
    let center = bounds.center();
    if bounds.size.width < bounds.size.height {
        bounds.origin.x = window.pixel_snap(center.x - thickness / 2.);
        bounds.size.width = thickness;
    } else {
        bounds.origin.y = window.pixel_snap(center.y - thickness / 2.);
        bounds.size.height = thickness;
    }
    bounds
}

/// Equal-width logarithmic bands and their vertical display range in dB.
pub struct Spectrum {
    pub levels: Vec<Option<f32>>,
    pub min_db: f32,
    pub max_db: f32,
    pub color: u32,
}

impl Spectrum {
    fn span(&self) -> f32 {
        (self.max_db - self.min_db).max(f32::EPSILON)
    }
}

/// Common horizontal scale and cursor for the stacked frequency views.
pub struct FrequencyPlot {
    pub cursor_hz: f32,
    pub nyquist_hz: f32,
    pub minor_grid: bool,
}

enum Series {
    Response(ResponseAxis, Vec<Trace>),
    History { back: f32, span: f32, stopped: bool },
    Spectrum(Spectrum),
}

impl FrequencyPlot {
    /// The first trace is emphasized and drawn on top of the others.
    pub fn response(self, axis: ResponseAxis, traces: Vec<Trace>) -> impl IntoElement {
        self.canvas(Series::Response(axis, traces))
    }

    /// Transparent axes over a spectrograph. Offset and visible span are in seconds.
    pub fn history(self, back: f32, span: f32, stopped: bool) -> impl IntoElement {
        self.canvas(Series::History {
            back,
            span,
            stopped,
        })
    }

    /// Levels in dB for equal-width logarithmic bands. Missing bands are left blank.
    pub fn spectrum(self, spectrum: Spectrum) -> impl IntoElement {
        self.canvas(Series::Spectrum(spectrum))
    }

    fn canvas(self, series: Series) -> impl IntoElement {
        canvas(
            |_, _, _| (),
            move |bounds, (), window, cx| {
                let zoom = audio_toolkit_theme::interface_scale(window);
                if bounds.size.width < px(80.) * zoom || bounds.size.height < px(48.) * zoom {
                    return;
                }
                window.with_content_mask(Some(ContentMask { bounds }), |window| {
                    Plot::new(self, series, bounds, zoom).paint(window, cx);
                });
            },
        )
        .size_full()
    }
}

struct Plot {
    scale: FrequencyPlot,
    series: Series,
    bounds: Bounds<Pixels>,
    zoom: f32,
    width: f32,
    height: f32,
    top: f32,
    bottom: f32,
    overlap: f32,
    cursor: f32,
}

impl Plot {
    fn new(scale: FrequencyPlot, series: Series, bounds: Bounds<Pixels>, zoom: f32) -> Self {
        let width = f32::from(bounds.size.width / zoom);
        let height = f32::from(bounds.size.height / zoom).round();
        let overlap = if series.is_phase() {
            ((height - 40.) * 0.12).min(18.)
        } else {
            0.
        };
        let (top, bottom) = match series {
            Series::History { .. } => (20., height),
            Series::Spectrum(_) => (30., height),
            _ => (30. + overlap / 2., height - 10. - overlap / 2.),
        };
        Self {
            series,
            bounds,
            zoom,
            width,
            height,
            top,
            bottom,
            overlap,
            cursor: frequency_x(scale.cursor_hz) * width,
            scale,
        }
    }

    fn at(&self, x: f32, y: f32) -> gpui::Point<Pixels> {
        self.bounds.origin + point(px(x), px(y)) * self.zoom
    }

    fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(self.at(x, y), size(px(w * self.zoom), px(h * self.zoom)))
    }

    fn paint(&self, window: &mut Window, cx: &mut App) {
        let tag = label(window, format_hz(self.scale.cursor_hz), THEME.colors.accent);
        let half = f32::from(tag.width / self.zoom) / 2. + 4.;
        let margin = (half + 1.).min(self.width * 0.5);
        let tag_x = self.cursor.clamp(margin, self.width - margin);
        let inset = self.width * frequency_x(20.);
        let mut labels = Vec::new();
        self.rows(window, &mut labels, tag_x, half, inset);
        self.columns(window, &mut labels, tag_x, half, inset);
        let dots = match &self.series {
            Series::History { back, .. } => {
                if *back > 0. {
                    window.paint_quad(fill(
                        hairline(
                            window,
                            self.rect(0., (self.top + self.bottom) / 2. - 0.5, self.width, 1.),
                        ),
                        rgb(THEME.plot.history_cursor),
                    ));
                }
                Vec::new()
            }
            Series::Spectrum(spectrum) => {
                self.fade_grid(window, inset);
                self.draw_spectrum(window, spectrum);
                Vec::new()
            }
            Series::Response(axis, traces) => {
                self.fade_grid(window, inset);
                self.draw_traces(window, *axis, traces)
            }
        };
        self.paint_cursor(window, inset);
        for (y, color) in dots {
            let radius = THEME.radius.cursor_dot;
            let dot = self.rect(self.cursor - radius, y - radius, radius * 2., radius * 2.);
            window.paint_quad(fill(dot, rgb(color)).corner_radii(px(radius) * self.zoom));
        }
        let tag_height = THEME.font.plot_line + 6.;
        let chip = self.rect(
            tag_x - half,
            self.height - tag_height - 1.,
            2. * half,
            tag_height,
        );
        window.paint_quad(
            fill(chip, rgb(THEME.colors.selected()))
                .corner_radii(px(THEME.radius.control) * self.zoom),
        );
        for (text, x, y) in labels {
            let origin = self.at(x, y - THEME.font.plot_line / 2. - 0.5);
            if matches!(self.series, Series::History { .. } | Series::Spectrum(_)) {
                // Darken the outline behind the time and frequency scales on bright bins.
                let outline = label(window, text.text.to_string(), THEME.colors.panel);
                for (dx, dy) in [(-1., 0.), (1., 0.), (0., -1.), (0., 1.)] {
                    let _ = outline.paint(
                        origin + point(px(dx), px(dy)),
                        px(THEME.font.plot_line) * self.zoom,
                        TextAlign::Left,
                        None,
                        window,
                        cx,
                    );
                }
            }
            let _ = text.paint(
                origin,
                px(THEME.font.plot_line) * self.zoom,
                TextAlign::Left,
                None,
                window,
                cx,
            );
        }
        let origin = chip.origin + point(px(4.), px(3.5)) * self.zoom;
        let _ = tag.paint(
            origin,
            px(THEME.font.plot_line) * self.zoom,
            TextAlign::Left,
            None,
            window,
            cx,
        );
    }

    fn draw_spectrum(&self, window: &mut Window, spectrum: &Spectrum) {
        let levels = &spectrum.levels;
        let mut path = PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
            line_width: 1.6 * self.zoom,
            line_join: LineJoin::Round,
            ..Default::default()
        }));
        let step = self.width / levels.len().max(1) as f32;
        let end = self.width * frequency_x(self.scale.nyquist_hz);
        let mut connected = false;
        for (i, level) in levels.iter().enumerate() {
            let left = i as f32 * step;
            if left >= end {
                break;
            }
            let Some(db) = level.filter(|db| db.is_finite()) else {
                connected = false;
                continue;
            };
            // Center each point in its band, including a partial band at Nyquist.
            let x = (left + (left + step).min(end)) * 0.5;
            let y = self.top + (spectrum.max_db - db) / spectrum.span() * (self.bottom - self.top);
            let p = self.at(x, y);
            if connected {
                path.line_to(p);
            } else {
                path.move_to(p);
                connected = true;
            }
        }
        if let Ok(path) = path.build() {
            window.paint_path(path, rgb(spectrum.color));
        }
    }

    fn paint_cursor(&self, window: &mut Window, inset: f32) {
        let blank = self.width * (1. - frequency_x(self.scale.nyquist_hz));
        self.fade(window, Edge::Left, 1., inset);
        self.fade(window, Edge::Right, blank.max(1.).min(inset), inset);
        let history = matches!(self.series, Series::History { .. });
        let start = if history { self.top as usize } else { 0 };
        for y in (start..self.height as usize).step_by(6) {
            window.paint_quad(fill(
                hairline(window, self.rect(self.cursor - 0.5, y as f32, 1., 3.)),
                rgba(THEME.plot.cursor_rgba),
            ));
        }
        if history {
            let reach = 14f32.min((self.height - self.top) * 0.24);
            self.fade(window, Edge::Top, self.top + 1., self.top + reach);
            self.fade(window, Edge::Bottom, 1., reach);
        } else if self.series.is_phase() {
            self.fade(
                window,
                Edge::Top,
                self.top - self.overlap + 1.,
                self.top + 4.,
            );
            let margin = self.height - self.bottom - self.overlap;
            self.fade(
                window,
                Edge::Bottom,
                margin + 1.,
                margin + self.overlap + 4.,
            );
        } else {
            for edge in [Edge::Top, Edge::Bottom] {
                self.fade(window, edge, 7., 28f32.min(0.24 * self.height));
            }
        }
    }
}
