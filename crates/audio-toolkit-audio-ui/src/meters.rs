use crate::{clip_light, level_bar, scale::compact_meter_scale};
use audio_toolkit_theme::THEME;
use audio_toolkit_ui::{row, Form};
use audio_toolkit_units::SamplePeak;
use gpui::{container_query, div, prelude::*, px, rgb, Context, Role, Window};

const VALUE_WIDTH: f32 = 61.;
const CLIP_WIDTH: f32 = 15.;
const MIN_BAR_WIDTH: f32 = 38.;
const READOUT_WIDTH: f32 = VALUE_WIDTH + CLIP_WIDTH;

struct Channel {
    label: String,
    peak: SamplePeak,
    full_scale_blocks: usize,
    acknowledged: usize,
}

impl Channel {
    fn lit(&self) -> bool {
        self.full_scale_blocks > self.acknowledged
    }

    fn reading(&self) -> String {
        let db = self.peak.dbfs();
        if db.abs() < 0.05 {
            "0.0".into()
        } else if db.is_finite() {
            format!("{db:.1}").replace('-', "−")
        } else {
            "−∞".into()
        }
    }
}

/// A playback row and selected inputs sharing a scale. Keep one entity per sweep
/// or call reset before feeding the first snapshot of the next sweep.
pub struct LevelMeters {
    channels: Vec<Channel>,
    sweep: u64,
    label_width: f32,
}

impl LevelMeters {
    /// Input device indices are zero-based, in recording order.
    pub fn new(inputs: &[u16], _cx: &mut Context<Self>) -> Self {
        let labels = std::iter::once("Out".to_owned()).chain(
            inputs
                .iter()
                .map(|&index| format!("In {}", usize::from(index) + 1)),
        );
        let mut label_width = 26_f32;
        let channels = labels
            .map(|label| {
                label_width = label_width.max(label.len() as f32 * 6. + 2.);
                Channel {
                    label,
                    peak: SamplePeak::default(),
                    full_scale_blocks: 0,
                    acknowledged: 0,
                }
            })
            .collect();
        Self {
            channels,
            sweep: 0,
            label_width,
        }
    }

    pub fn reset(&mut self, cx: &mut Context<Self>) {
        self.sweep += 1;
        for channel in &mut self.channels {
            channel.peak = SamplePeak::default();
            channel.full_scale_blocks = 0;
            channel.acknowledged = 0;
        }
        cx.notify();
    }

    pub fn set_playback(&mut self, peak: SamplePeak, cx: &mut Context<Self>) {
        if self.channels[0].peak != peak {
            self.channels[0].peak = peak;
            cx.notify();
        }
    }

    /// Use the input's ordinal in the selection and cumulative native hit count.
    pub fn set_input(
        &mut self,
        ordinal: usize,
        peak: SamplePeak,
        full_scale_blocks: usize,
        cx: &mut Context<Self>,
    ) {
        let channel = &mut self.channels[1 + ordinal];
        if channel.peak != peak || channel.full_scale_blocks != full_scale_blocks {
            channel.peak = peak;
            channel.full_scale_blocks = full_scale_blocks;
            cx.notify();
        }
    }

    fn channel(
        &self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        // Each visible copy shares the readings but has its own Tab stops.
        let handles = window.use_keyed_state(("meter-focus", index), cx, |_, cx| {
            (cx.focus_handle().tab_stop(true), cx.focus_handle())
        });
        let (focus, clip_focus) = handles.read(cx).clone();
        let channel = &self.channels[index];
        let lit = channel.lit();
        let value = channel.reading();
        let reading = format!("{} {value} dBFS", channel.label);
        let db = channel.peak.dbfs();
        let warning = if lit { " · Clip" } else { "" };
        let count = channel.full_scale_blocks;
        let sweep = self.sweep;

        let group = div()
            .flex()
            .flex_wrap()
            .justify_end()
            .flex_none()
            .id(("meter", index))
            .track_focus(&focus)
            .debug_selector(move || format!("meter-{index}"))
            .role(Role::Group)
            .aria_label(format!("{reading}{warning}"))
            .focus_visible(|s| s.bg(rgb(THEME.colors.focus())));

        let signal = row()
            .gap_0()
            .flex_1()
            .min_w(px(self.label_width + MIN_BAR_WIDTH))
            .child(
                div()
                    .w(px(self.label_width))
                    .flex_none()
                    .child(channel.label.clone()),
            )
            .child(
                level_bar(db, None)
                    .flex_1()
                    .debug_selector(move || format!("meter-bar-{index}")),
            );

        let readout = container_query(move |size, _, _| {
            let font = if size.width < px(VALUE_WIDTH) {
                THEME.font.meter_scale
            } else {
                THEME.font.caption
            };
            row()
                .size_full()
                .justify_end()
                .text_size(px(font))
                .text_color(rgb(THEME.colors.value))
                .debug_selector(move || reading)
                .child(format!("{value} dBFS"))
        })
        .flex_1()
        .min_w_0();

        let clip = div()
            .w(px(CLIP_WIDTH))
            .flex_none()
            .when(index != 0, |slot| {
                slot.child(
                    // The row identifies the channel. A new sweep must also drop pending presses.
                    clip_light(("clip", sweep), &channel.label, lit)
                        .track_focus(&clip_focus)
                        .ml(px(-1.))
                        .debug_selector(move || {
                            format!("clip-{}-{index}", if lit { "lit" } else { "clear" })
                        })
                        .on_click(cx.listener(move |this, _, window, cx| {
                            // A reset can precede the next frame and leave the old light clickable.
                            if this.sweep != sweep {
                                return;
                            }
                            let channel = &mut this.channels[index];
                            channel.acknowledged = count;
                            focus.focus(window, cx);
                            cx.notify();
                        })),
                )
            });

        // Keep the label with its bar and let the reading and Clip wrap together.
        group.child(signal).child(
            row()
                .gap_0()
                .w(px(READOUT_WIDTH))
                .max_w_full()
                .child(readout)
                .child(clip),
        )
    }
}

impl Render for LevelMeters {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let form = Form::for_window(window);
        div()
            .flex()
            .flex_col()
            .flex_none()
            .child(form.heading("Levels"))
            .child(
                form.group()
                    .child(self.channel(0, window, cx))
                    .child(
                        container_query(|size, _, _| {
                            // Match the bar width on either side of the wrap point.
                            compact_meter_scale()
                                .when(size.width >= px(MIN_BAR_WIDTH + READOUT_WIDTH), |scale| {
                                    scale.mr(px(READOUT_WIDTH))
                                })
                        })
                        .w_auto()
                        .h(px(17.))
                        .ml(px(self.label_width)),
                    )
                    .children(
                        (1..self.channels.len()).map(|index| self.channel(index, window, cx)),
                    ),
            )
    }
}
