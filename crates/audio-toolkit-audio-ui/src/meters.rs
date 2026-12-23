use crate::{clip_light, level_bar, meter_scale};
use audio_toolkit_theme::THEME;
use audio_toolkit_ui::{row, Form};
use audio_toolkit_units::SamplePeak;
use gpui::{div, prelude::*, px, rgb, Context, FocusHandle, Role, Subscription, Window};

struct Channel {
    label: String,
    peak: SamplePeak,
    full_scale_blocks: usize,
    acknowledged: usize,
    focus: FocusHandle,
    _subscriptions: [Subscription; 2],
}

impl Channel {
    fn lit(&self) -> bool {
        self.full_scale_blocks > self.acknowledged
    }

    fn reading(&self) -> String {
        let db = self.peak.dbfs();
        let value = if db.abs() < 0.05 {
            "0.0".into()
        } else if db.is_finite() {
            format!("{db:.1}").replace('-', "−")
        } else {
            "−∞".into()
        };
        let warning = if self.lit() { " · Clip" } else { "" };
        format!("{} {value} dBFS{warning}", self.label)
    }
}

/// A playback row and selected inputs sharing a scale. Keep one entity per sweep
/// or call reset before feeding the first snapshot of the next sweep.
pub struct LevelMeters {
    channels: Vec<Channel>,
    pointer: Option<usize>,
    focused: Option<usize>,
    label_width: f32,
}

impl LevelMeters {
    /// Input device indices are zero-based, in recording order.
    pub fn new(inputs: &[u16], window: &mut Window, cx: &mut Context<Self>) -> Self {
        let labels = std::iter::once("Out".to_owned()).chain(
            inputs
                .iter()
                .map(|&index| format!("In {}", usize::from(index) + 1)),
        );
        let mut label_width = 26_f32;
        let channels = labels
            .enumerate()
            .map(|(index, label)| {
                label_width = label_width.max(label.len() as f32 * 6. + 2.);
                let focus = cx.focus_handle().tab_stop(true);
                let enter = cx.on_focus_in(&focus, window, move |this, _, cx| {
                    this.focused = Some(index);
                    this.pointer = None;
                    cx.notify();
                });
                let leave = cx.on_focus_out(&focus, window, move |this, _, _, cx| {
                    if this.focused == Some(index) {
                        this.focused = None;
                        cx.notify();
                    }
                });
                Channel {
                    label,
                    peak: SamplePeak::default(),
                    full_scale_blocks: 0,
                    acknowledged: 0,
                    focus,
                    _subscriptions: [enter, leave],
                }
            })
            .collect();
        Self {
            channels,
            pointer: None,
            focused: None,
            label_width,
        }
    }

    pub fn reset(&mut self, cx: &mut Context<Self>) {
        for channel in &mut self.channels {
            channel.peak = SamplePeak::default();
            channel.full_scale_blocks = 0;
            channel.acknowledged = 0;
        }
        cx.notify();
    }

    pub fn set_playback(&mut self, peak: SamplePeak, cx: &mut Context<Self>) {
        self.channels[0].peak = peak;
        cx.notify();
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
        channel.peak = peak;
        channel.full_scale_blocks = full_scale_blocks;
        cx.notify();
    }

    fn channel(&self, index: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let channel = &self.channels[index];
        let lit = channel.lit();
        let count = channel.full_scale_blocks;
        row()
            .gap_0()
            .id(("meter", index))
            .track_focus(&channel.focus)
            .debug_selector(move || format!("meter-{index}"))
            .role(Role::Group)
            .aria_label(channel.reading())
            .focus_visible(|s| s.bg(rgb(THEME.colors.focus())))
            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                if this.pointer != Some(index) {
                    this.pointer = Some(index);
                    cx.notify();
                }
            }))
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                if !*hovered && this.pointer == Some(index) {
                    this.pointer = None;
                    cx.notify();
                }
            }))
            .child(
                div()
                    .w(px(self.label_width))
                    .flex_none()
                    .child(channel.label.clone()),
            )
            .child(
                level_bar(channel.peak.dbfs(), None)
                    .flex_1()
                    .debug_selector(move || format!("level-bar-{index}")),
            )
            .child(div().w(px(13.)).flex_none().when(index != 0, |slot| {
                slot.child(
                    clip_light(("clip", index), &channel.label, lit)
                        .ml(px(-2.))
                        .debug_selector(move || {
                            format!("clip-{}-{index}", if lit { "lit" } else { "clear" })
                        })
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let channel = &mut this.channels[index];
                            // Only acknowledge the hit the user saw.
                            channel.acknowledged = count;
                            channel.focus.focus(window, cx);
                            cx.notify();
                        })),
                )
            }))
    }
}

impl Render for LevelMeters {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let form = Form::for_window(window);
        let active = self.pointer.or(self.focused);
        div()
            .flex()
            .flex_col()
            .flex_none()
            .child(form.heading("Levels").when_some(active, |heading, index| {
                let reading = self.channels[index].reading();
                heading.child(
                    div()
                        .text_size(px(THEME.font.caption))
                        .font_weight(THEME.font.regular)
                        .debug_selector({
                            let reading = reading.clone();
                            move || reading.clone()
                        })
                        .child(reading),
                )
            }))
            .child(
                form.group()
                    .child(self.channel(0, cx))
                    .child(meter_scale().ml(px(self.label_width)).mr(px(13.)))
                    .children((1..self.channels.len()).map(|index| self.channel(index, cx))),
            )
    }
}
