use crate::{clip_light, level_bar, scale::compact_meter_scale};
use audio_toolkit_theme::THEME;
use audio_toolkit_ui::{row, Form};
use audio_toolkit_units::SamplePeak;
use gpui::{container_query, div, prelude::*, px, rgb, Context, Div, Role, Window};

const VALUE_WIDTH: f32 = 61.;
const CLIP_WIDTH: f32 = 15.;
const COMPACT_VALUE_WIDTH: f32 = 33.;

// A copied Capture tile can leave just 52 px between the label and Clip.
// In that space the two readings share a unit on the scale row.
fn meter_line(graphic: Div, readout: impl FnOnce(Div, bool) -> Div + 'static) -> impl IntoElement {
    container_query(move |size, _, _| {
        let compact = size.width < px(VALUE_WIDTH + 38.);
        let (width, font) = if compact {
            (COMPACT_VALUE_WIDTH, THEME.font.meter_scale)
        } else {
            (VALUE_WIDTH, THEME.font.caption)
        };
        let column = div()
            .flex_none()
            .w(px(width))
            .text_right()
            .text_size(px(font));
        row()
            .size_full()
            .gap_0()
            .child(graphic.flex_1())
            .child(readout(column, compact))
    })
    .flex_1()
    .min_w_0()
}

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
        row()
            .gap_0()
            .id(("meter", index))
            .track_focus(&focus)
            .debug_selector(move || format!("meter-{index}"))
            .role(Role::Group)
            .aria_label(format!("{reading}{warning}"))
            .focus_visible(|s| s.bg(rgb(THEME.colors.focus())))
            .child(
                div()
                    .w(px(self.label_width))
                    .flex_none()
                    .child(channel.label.clone()),
            )
            .child(meter_line(
                level_bar(db, None).debug_selector(move || format!("meter-bar-{index}")),
                move |column, compact| {
                    column
                        .text_color(rgb(THEME.colors.value))
                        .debug_selector(move || reading)
                        .child(if compact {
                            value
                        } else {
                            format!("{value} dBFS")
                        })
                },
            ))
            .child(
                div()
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
                    }),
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
                        row()
                            .h(px(17.))
                            .ml(px(self.label_width))
                            .mr(px(CLIP_WIDTH))
                            .child(meter_line(compact_meter_scale(), |column, compact| {
                                column.when(compact, |unit| {
                                    unit.text_color(rgb(THEME.colors.caption))
                                        .debug_selector(|| "meter-unit".into())
                                        .child("dBFS")
                                })
                            })),
                    )
                    .children(
                        (1..self.channels.len()).map(|index| self.channel(index, window, cx)),
                    ),
            )
    }
}
