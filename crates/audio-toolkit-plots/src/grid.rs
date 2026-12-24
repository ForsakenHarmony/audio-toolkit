use super::{
    frequency_x, Plot,
    ResponseAxis::{Magnitude, Phase},
    Series,
};
use audio_toolkit_theme::THEME;
use gpui::{fill, px, rgb, rgba, ShapedLine, Window};

impl Series {
    fn tick_count(&self, height: f32) -> usize {
        match self {
            Self::History { .. } if height >= 100. => 5,
            Self::History { .. } => 2,
            _ if height < 76. => 2,
            Self::Response(Magnitude { .. }, _) | Self::Spectrum(_) if height > 160. => 6,
            _ => 4,
        }
    }

    /// The fraction increases downwards, starting at the top grid line.
    fn tick(&self, fraction: f32) -> (f32, String) {
        let value = match self {
            Self::Response(Magnitude { range_db, .. }, _) => range_db * (1. - 2. * fraction),
            Self::Response(Phase { wrap_degrees }, _) => 360. * (1. - fraction) - wrap_degrees,
            Self::Spectrum(spectrum) => spectrum.max_db - fraction * spectrum.span(),
            Self::History { back, span, .. } => back + span * fraction,
        };
        let rounded = value.round() as i32;
        let name = match self {
            Self::Response(Phase { .. }, _) => format!("{rounded}°"),
            Self::History { stopped, .. } if value == 0. => {
                (if *stopped { "0s" } else { "Now" }).to_string()
            }
            Self::History { .. } => format!("−{rounded}s"),
            _ => rounded.to_string(),
        };
        (value, name)
    }
}

impl Plot {
    pub(super) fn rows(
        &self,
        window: &mut Window,
        labels: &mut Vec<(ShapedLine, f32, f32)>,
        tag_x: f32,
        half: f32,
        inset: f32,
    ) {
        let ticks = self.series.tick_count(self.height - 40.);
        let coherence = self.series.shows_coherence() && self.width >= 340.;
        for i in 0..=ticks {
            let t = i as f32 / ticks as f32;
            let y = (self.top + t * (self.bottom - self.top)).round();
            let (value, name) = self.series.tick(t);
            if i != 0 && i != ticks {
                let color = match self.series {
                    Series::History { .. } => rgba(THEME.plot.history_horizontal_rgba),
                    _ if value.abs() < 0.001 => rgb(THEME.colors.outline),
                    _ => rgb(THEME.colors.border),
                };
                window.paint_quad(fill(
                    crate::hairline(window, self.rect(0., y, self.width, 1.)),
                    color,
                ));
            }
            let center = (y + 0.5).clamp(30., self.height - 10.);
            let mut add_label = |text: ShapedLine, right: bool| {
                let width = f32::from(text.width / self.zoom);
                let x = if right { self.width - 8. - width } else { 8. };
                if center > self.height - 21. {
                    let end = if right { "20k" } else { "20" };
                    let end_width = f32::from(
                        label(window, end.into(), THEME.colors.caption).width / self.zoom,
                    );
                    if 12. + width + end_width / 2. > inset
                        || (tag_x - x - width / 2.).abs() < half + width / 2.
                    {
                        return;
                    }
                }
                labels.push((text, x, center));
            };
            add_label(label(window, name, THEME.colors.caption), false);
            if coherence && (ticks != 6 || i % 2 == 0) {
                add_label(
                    label(
                        window,
                        format!("{:.0}%", 100. * (1. - t)),
                        THEME.plot.coherence,
                    ),
                    true,
                );
            }
        }
    }

    pub(super) fn columns(
        &self,
        window: &mut Window,
        labels: &mut Vec<(ShapedLine, f32, f32)>,
        tag_x: f32,
        half: f32,
        inset: f32,
    ) {
        let mut last = -100.;
        let end_half =
            f32::from(label(window, "20k".into(), THEME.colors.caption).width / self.zoom) / 2.;
        for base in [10, 100, 1000, 10000] {
            for n in 1..=9 {
                let hz = base * n;
                if !(20..=20000).contains(&hz) {
                    continue;
                }
                let x = (frequency_x(hz as f32) * self.width).round();
                let major = matches!(n, 1 | 2 | 5);
                if !major && !self.scale.minor_grid {
                    continue;
                }
                let (top, color) = match self.series {
                    Series::History { .. } => (self.top, rgba(THEME.plot.history_vertical_rgba)),
                    _ => (
                        0.,
                        rgb(if major {
                            THEME.colors.border
                        } else {
                            THEME.colors.surface
                        }),
                    ),
                };
                window.paint_quad(fill(
                    crate::hairline(window, self.rect(x, top, 1., self.height - top)),
                    color,
                ));
                if !major {
                    continue;
                }
                let name = if hz >= 1000 {
                    format!("{}k", hz / 1000)
                } else {
                    hz.to_string()
                };
                let text = label(window, name, THEME.colors.caption);
                let a = f32::from(text.width / self.zoom) / 2.;
                let center = (x + 0.5).min(self.width - a - 8.);
                if (hz < 20000 && center + a + 10. > self.width - inset - end_half)
                    || center - a < last + 10.
                    || (tag_x - center).abs() < half + a + 4.
                {
                    continue;
                }
                labels.push((text, center - a, self.height - 9.));
                last = center + a;
            }
        }
    }
}

pub(super) fn label(window: &Window, text: String, color: u32) -> ShapedLine {
    let mut run = window.text_style().to_run(text.len());
    run.color = rgb(color).into();
    window.text_system().shape_line(
        text.into(),
        px(THEME.font.plot) * audio_toolkit_theme::interface_scale(window),
        &[run],
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn response_grid_follows_the_selected_vertical_scale() {
        let phase = Series::Response(Phase { wrap_degrees: 90. }, vec![]);
        assert_eq!(phase.tick(0.).1, "270°");
        assert_eq!(phase.tick(1.).1, "-90°");

        let magnitude = Series::Response(
            Magnitude {
                range_db: 24.,
                show_coherence: true,
            },
            vec![],
        );
        assert_eq!(magnitude.tick(0.5).0, 0.);
        assert_eq!(magnitude.tick(1.).0, -24.);
        assert!(magnitude.shows_coherence());
        assert!(!phase.shows_coherence());
    }

    #[test]
    fn spectrum_ticks_follow_the_supplied_limits() {
        let series = Series::Spectrum(crate::Spectrum {
            levels: vec![],
            min_db: -60.,
            max_db: 0.,
            color: THEME.colors.signal,
        });
        assert_eq!(series.tick(0.).0, 0.);
        assert_eq!(series.tick(0.5).0, -30.);
        assert_eq!(series.tick(1.).0, -60.);
    }

    #[test]
    fn history_grid_distinguishes_live_paused_and_scrubbed_frames() {
        let history = |back, stopped| Series::History {
            back,
            span: 10.,
            stopped,
        };
        assert_eq!(history(0., false).tick(0.).1, "Now");
        assert_eq!(history(0., true).tick(0.).1, "0s");
        assert_eq!(history(10., false).tick(0.5).1, "−15s");
    }
}
