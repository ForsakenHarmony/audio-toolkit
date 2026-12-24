//! A looping one-minute demo spectrograph. Upload once and pan the texture when seeking.
use crate::{
    comparison::{frequency_at, frequency_x, NYQUIST_HZ},
    layout::{Rect, TileId},
    AudioToolkitApp,
};
use audio_toolkit_theme::{ui, with_alpha, THEME};
use gpui::{
    canvas, div, point, prelude::*, px, rgb, size, Bounds, Context, Div, IntoElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, RenderImage, ScrollEvent,
};
use image::{Frame, Rgba, RgbaImage};
use std::sync::Arc;

const BINS: usize = 900;
const FPS: usize = 20;
const DURATION: f32 = 60.;
const ROWS: usize = FPS * 60;

fn palette(level: f32, colors: &[u32]) -> Rgba<u8> {
    let intervals = colors.len().saturating_sub(1);
    let v = ((level + 85.) * 4.25).round().clamp(0., 255.) * intervals as f32 / 255.;
    let i = (v as usize).min(intervals.saturating_sub(1));
    let a = colors.get(i).copied().unwrap_or(THEME.colors.panel);
    let b = colors.get(i + 1).copied().unwrap_or(a);
    let mix = |shift: u32| {
        let channel = |rgb: u32| ((rgb >> shift) & 255) as f32;
        let start = channel(a);
        (start + (channel(b) - start) * (v - i as f32)).round() as u8
    };
    Rgba([mix(0), mix(8), mix(16), 255])
}

// The prototype's seeded spectrum. Keeping it deterministic makes a stationary cursor reproducible.
fn generate_row(time: f32, row: &mut [f32]) {
    let beat = time * 1.86;
    let kick = (-6. * beat.fract()).exp();
    let snare = (-9. * ((beat + 0.95) % 2.)).exp();
    let notes = [0., 5., 7., 3., 0., -2., -5., 7.];
    let pitch = 110. * 2f32.powf(notes[(beat / 2.) as usize % 8] / 12.);
    let mut seed = (time * 5000.).round() as u32 + 7;
    let mut noise = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed as f32 / 4294967296. - 0.5
    };
    let mut grain = 0.;
    let envelope = 7. * (beat * std::f32::consts::PI).sin().powi(6);
    for (i, power) in row.iter_mut().enumerate() {
        let x = i as f32 / BINS as f32;
        let f = frequency_at(x);
        if f > NYQUIST_HZ {
            break;
        }
        let u = (f / 20.).log10() / 3.;
        let k = (f / pitch).round();
        let harmonic = if (1.0..=23.0).contains(&k) {
            (32. - 8. * k.ln()) * (-((f - k * pitch) / (3. + k * 2.)).powi(2)).exp()
        } else {
            0.
        };
        grain = 0.85 * grain + noise() * 5.;
        *power = -67.
            + 5. * (45. * u).sin()
            + 4. * (16. * u).cos()
            + 4. * (time * 3.).sin()
            + grain
            + noise() * 9.
            - 23. * (2. * x - 1.).powi(8)
            + 23. * kick * (-((u - 0.16) / 0.07).powi(2)).exp()
            + 7. * kick
            + 12. * snare
            + harmonic
            + envelope * (-((u - 0.85) / 0.1).powi(2)).exp();
    }
}

pub(crate) struct History {
    samples: Vec<f32>,
    head: usize,
    texture: Arc<RenderImage>,
    overview: Arc<RenderImage>,
    pub back: f32,
    pub span: f32,
}

impl History {
    pub fn new() -> Self {
        let mut samples = vec![-85.; ROWS * BINS];
        for (i, row) in samples.as_chunks_mut::<BINS>().0.iter_mut().enumerate() {
            generate_row((ROWS - i) as f32 / FPS as f32, row);
        }
        let colors = THEME.plot.spectrogram;
        let tape = RgbaImage::from_fn(BINS as u32, ROWS as u32, |x, y| {
            palette(samples[y as usize * BINS + x as usize], colors)
        });
        let overview = RgbaImage::from_fn(ROWS as u32, 32, |x, y| {
            *tape.get_pixel(BINS as u32 - 1 - y * BINS as u32 / 32, ROWS as u32 - 1 - x)
        });
        let image = |data| Arc::new(RenderImage::new([Frame::new(data)]));
        Self {
            samples,
            head: 0,
            texture: image(tape),
            overview: image(overview),
            back: 0.,
            span: 10.,
        }
    }

    pub fn advance(&mut self, seconds: f32) {
        // Keep the frame under the scrubber stationary while reviewing history.
        if self.back == 0. {
            let frames = (seconds * FPS as f32).round() as usize;
            self.head = (self.head + ROWS - frames % ROWS) % ROWS;
        }
    }

    pub fn zoom(&mut self, span: f32) {
        self.span = span.clamp(5., 20.);
        self.seek(self.back);
    }
    fn seek(&mut self, back: f32) {
        self.back = back.clamp(0., DURATION - self.span);
    }

    pub fn age(&self) -> f32 {
        if self.back > 0. {
            self.back + self.span / 2.
        } else {
            0.
        }
    }

    pub fn spectrum(&self) -> &[f32] {
        let row = (self.head + (self.age() * FPS as f32).round() as usize) % ROWS;
        &self.samples[row * BINS..(row + 1) * BINS]
    }

    pub fn level(&self, hz: f32) -> String {
        if hz > NYQUIST_HZ {
            return "No data".into();
        }
        let col = (frequency_x(hz) * BINS as f32) as usize;
        format!("{:.1} dBFS", self.spectrum()[col])
    }

    fn raster(&self) -> impl IntoElement {
        let data = self.texture.clone();
        let back = (self.head as f32 / FPS as f32 + self.back) % DURATION;
        let span = self.span;
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let top = px(20.) * audio_toolkit_theme::interface_scale(window);
                let h = (bounds.size.height - top).max(px(0.));
                let origin = bounds.origin + point(px(0.), top);
                let visible = Bounds::new(origin, size(bounds.size.width, h));
                let image = Bounds::new(
                    origin - point(px(0.), h * (back / span)),
                    size(bounds.size.width, h * (DURATION / span)),
                );
                let _ =
                    window.paint_image(visible, image, Default::default(), data.clone(), 0, false);
                if back + span > DURATION {
                    let mut next = image;
                    next.origin.y += image.size.height;
                    let _ = window.paint_image(visible, next, Default::default(), data, 0, false);
                }
            },
        )
        .absolute()
        .inset_0()
    }
}

pub(crate) fn ramp() -> Div {
    div()
        .flex()
        .w(ui(64.))
        .h(ui(7.))
        .rounded(ui(THEME.radius.small))
        .overflow_hidden()
        .children(THEME.plot.spectrogram.windows(2).map(|pair| {
            div().flex_1().h_full().bg(gpui::linear_gradient(
                90.,
                gpui::linear_color_stop(rgb(pair[0]), 0.),
                gpui::linear_color_stop(rgb(pair[1]), 1.),
            ))
        }))
}

impl AudioToolkitApp {
    pub(crate) fn history_view(&self, id: TileId, rect: Rect, cx: &mut Context<Self>) -> Div {
        let history = &self.history;
        let plot = self
            .cursor_surface(cx)
            .flex_1()
            .relative()
            .overflow_hidden()
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| {
                let delta = event.delta.pixel_delta(px(24.));
                let shift = if delta.x.abs() > delta.y.abs() {
                    delta.x
                } else {
                    delta.y
                };
                this.history
                    .seek(this.history.back - f32::from(shift) * 0.01);
                cx.notify();
            }))
            .child(history.raster())
            .child(crate::plots::history_axes(
                &self.comparison,
                history,
                self.transport.stopped(),
            ));
        div()
            .size_full()
            .flex()
            .flex_col()
            .when(rect.h > 46., |s| s.child(plot))
            .child(self.scrubber(id, rect, cx))
    }

    fn scrubber(&self, id: TileId, rect: Rect, cx: &mut Context<Self>) -> Div {
        let history = &self.history;
        let preview = history.overview.clone();
        let offset = history.head as f32 / ROWS as f32;
        let (back, span) = (history.back, history.span);
        let (bounds, probe) = audio_toolkit_ui::control_bounds();
        let seek = move |x: gpui::Pixels| {
            let track = bounds.get();
            let fraction = (x - track.left()) / track.size.width.max(px(1.));
            DURATION * (1. - fraction) - span / 2.
        };
        let drag_seek = seek.clone();
        let overview = div()
            .debug_selector(|| "history-overview".into())
            .relative()
            .child(probe)
            .flex_1()
            .h_full()
            .cursor(gpui::CursorStyle::ResizeLeftRight)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    this.history.seek(seek(e.position.x));
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                if e.dragging() && this.drag.is_none() {
                    this.history.seek(drag_seek(e.position.x));
                    cx.notify();
                }
            }))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        // The overview runs left to right, oldest to newest.
                        let mut image = bounds;
                        image.origin.x += image.size.width * offset;
                        let _ = window.paint_image(
                            bounds,
                            image,
                            Default::default(),
                            preview.clone(),
                            0,
                            false,
                        );
                        if offset > 0. {
                            image.origin.x -= image.size.width;
                            let _ = window.paint_image(
                                bounds,
                                image,
                                Default::default(),
                                preview,
                                0,
                                false,
                            );
                        }
                        window.paint_quad(gpui::fill(
                            bounds,
                            with_alpha(THEME.colors.base, THEME.opacity.history_shade),
                        ));
                        let mut thumb = bounds;
                        thumb.origin.x += bounds.size.width * (1. - (back + span) / DURATION);
                        thumb.size.width = bounds.size.width * (span / DURATION);
                        window.paint_quad(gpui::fill(
                            thumb,
                            with_alpha(THEME.colors.accent, THEME.opacity.scrubber),
                        ));
                        for x in [thumb.left(), thumb.right() - px(1.)] {
                            window.paint_quad(gpui::fill(
                                Bounds::new(point(x, thumb.top()), size(px(1.), thumb.size.height)),
                                rgb(THEME.colors.accent),
                            ));
                        }
                    },
                )
                .size_full(),
            );
        let zoom = |label: &'static str, multiplier: f32| {
            div()
                .id(label)
                .w(ui(19.))
                .h(ui(18.))
                .rounded(ui(THEME.radius.small))
                .text_center()
                .bg(rgb(THEME.colors.base))
                .border_1()
                .border_color(rgb(THEME.colors.border))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(THEME.colors.hover)))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.history.zoom(span * multiplier);
                    cx.notify();
                }))
        };
        div()
            .flex()
            .items_center()
            .h(ui(24.))
            .mt_auto()
            .flex_none()
            .bg(rgb(THEME.colors.surface))
            .px(ui(6.))
            .gap(ui(5.))
            .child(
                div()
                    .w(ui(27.))
                    .whitespace_nowrap()
                    .text_size(ui(THEME.font.compact))
                    .text_color(rgb(THEME.colors.muted))
                    .child("−60 s"),
            )
            .child(zoom("−", 2.))
            .child(zoom("+", 0.5))
            .child(overview)
            .child(
                div()
                    .id("latest")
                    .w(ui(30.))
                    .text_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(THEME.colors.hover)))
                    .child(if self.transport.stopped() {
                        "0 s"
                    } else {
                        "Live"
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.history.seek(0.);
                        cx.notify();
                    })),
            )
            .when(self.workspace.layout().can_fold(id), |s| {
                s.child(
                    div()
                        .id("fold-history")
                        .w(ui(18.))
                        .text_center()
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(THEME.colors.hover)))
                        .child(if rect.h <= 46. { "⌃" } else { "⌄" })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.workspace.tiling_mut().set_folded(id, rect.h > 46.);
                            cx.notify();
                        })),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(debug_assertions)]
    #[test]
    fn scrubber_midpoint_seeks_to_half_the_buffer_with_and_without_fold_button() {
        use crate::test_support::{click, setup};
        let (cx, window, mut ui) = setup();
        for maximized in [false, true] {
            if maximized {
                click(&mut ui, "actions-history");
                click(&mut ui, "Maximize tile");
            }
            let track = ui.debug_bounds("history-overview").unwrap();
            ui.simulate_click(track.center(), Default::default());
            let age = cx.read(|cx| window.read(cx).unwrap().history.age());
            assert!((age - DURATION / 2.).abs() < 0.01, "age = {age}");
            ui.simulate_click(
                point(track.left() + track.size.width * 0.25, track.center().y),
                Default::default(),
            );
            let age = cx.read(|cx| window.read(cx).unwrap().history.age());
            assert!((age - DURATION * 0.75).abs() < 0.01, "age = {age}");
        }
    }

    #[test]
    fn history_readout_respects_buffer_bounds_and_the_nyquist_limit() {
        let mut history = History::new();
        history.seek(90.);
        assert_eq!(history.back, DURATION - history.span);
        history.zoom(20.);
        assert_eq!(history.back, DURATION - 20.);
        assert_eq!(history.level(frequency_at(1.)), "No data");
        assert!(history.level(NYQUIST_HZ).ends_with(" dBFS"));
        history.seek(-1.);
        assert_eq!(history.age(), 0.);
    }

    #[test]
    fn scrubbing_holds_the_spectrum_until_returning_to_the_live_loop() {
        let mut history = History::new();
        let initial = history.spectrum().to_vec();
        history.advance(0.1);
        assert_ne!(history.spectrum(), initial);

        history.seek(5.);
        let held = history.spectrum().to_vec();
        history.advance(1.);
        assert_eq!(history.spectrum(), held);

        history.seek(0.);
        history.advance(DURATION - 0.1);
        assert_eq!(history.spectrum(), initial);
    }
}
