use super::MeasurementWorkspace;
use crate::capture::{Analysis, SweepItem};
use audio_toolkit_analysis::ChannelRole;
use audio_toolkit_measurement::{Channel, StreamInfo, Sweep};
use audio_toolkit_theme::THEME;
use audio_toolkit_ui::{action_button, details_header, details_row, details_table, form_body};
use gpui::{div, prelude::*, px, rgb, Context, Div};

impl MeasurementWorkspace {
    pub(super) fn inspector(&self, width: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let fields = InspectorFields {
            stacked: width < 190.,
        };
        let body = form_body().text_size(px(THEME.font.compact));
        let Some(index) = self.project.selection() else {
            return body
                .text_color(rgb(THEME.colors.muted))
                .child("Select a sweep to inspect its recording.")
                .whitespace_normal()
                .into_any_element();
        };
        let item = &self.project.sweeps()[index];
        let recording = &item.recording;
        let playback = recording.playback();
        let input = item.input();
        let streams = recording.streams();
        let settings = playback.sweep.settings();
        let rate = streams.input.rate_hz;
        let error = item.error();
        let scroll_id = if error.is_some() {
            "failed-recording"
        } else {
            "recording"
        };
        body.id((scroll_id, index))
            .pb(px(19.))
            .when(input.reached_full_scale, |body| {
                body.child(
                    div()
                        .debug_selector(|| "clipping-warning".into())
                        .flex_none()
                        .whitespace_normal()
                        .text_color(rgb(THEME.plot.reference))
                        .child(format!(
                            "{} · Possible input clipping",
                            input.channel.description
                        )),
                )
            })
            .when_some(error, |body, message| {
                body.child(
                    div()
                        .id("analysis-error")
                        .role(gpui::Role::Alert)
                        .debug_selector(|| "analysis-error".into())
                        .flex_none()
                        .whitespace_normal()
                        .py(px(4.))
                        .text_color(rgb(THEME.plot.reference))
                        .child(message),
                )
            })
            .when(item.can_retry(), |body| {
                body.child(
                    action_button("retry-analysis", "Retry analysis")
                        .disabled(self.project.busy())
                        .on_click(cx.listener(|this, _, _, cx| this.retry_analysis(cx))),
                )
            })
            .child(fields.table(
                "Recording",
                [
                    ("Actual rate", audio_toolkit_plots::format_hz(rate as f32)),
                    ("Host", recording.config().host.clone()),
                    ("Input device", streams.input.device_description.clone()),
                    ("Input channel", channel_label("Input", &input.channel)),
                    ("Output device", streams.output.device_description.clone()),
                    ("Output channel", channel_label("Output", &playback.output)),
                ],
            ))
            .child(fields.analysis(item))
            .child(fields.table(
                "Stimulus",
                [
                    ("Logarithmic sweep", format!("{} s", Sweep::SECONDS)),
                    (
                        "Frequency",
                        format!(
                            "{} Hz – {}",
                            Sweep::START_HZ,
                            audio_toolkit_plots::format_hz(playback.sweep.end_hz() as f32)
                        ),
                    ),
                    ("Playback peak", format!("{:.0} dBFS", settings.peak_dbfs)),
                    ("Lead-in", format!("{} ms", settings.lead_in.as_millis())),
                    ("Tail", format!("{} ms", settings.tail.as_millis())),
                ],
            ))
            .child(fields.stream("Input stream", &streams.input, input.samples.len()))
            .child(fields.stream("Output stream", &streams.output, playback.samples.len()))
            .when_some(streams.minimum_round_trip_frames, |s, frames| {
                s.child(fields.table("Timing", [("Min. round trip", format!("{frames} frames"))]))
            })
            .map(audio_toolkit_ui::scrollable)
            .into_any_element()
    }
}

fn channel_label(direction: &str, channel: &Channel) -> String {
    let name = format!("{direction} {}", channel.index + 1);
    if channel.description.is_empty() || channel.description == name {
        name
    } else {
        format!("{name} · {}", channel.description)
    }
}

struct InspectorFields {
    stacked: bool,
}

impl InspectorFields {
    fn analysis(&self, item: &SweepItem) -> Div {
        let (heading, input, output) = match &item.analysis {
            Analysis::Complete(m) => (
                "Analysis",
                m.channel(ChannelRole::Measurement),
                m.channel(ChannelRole::Reference),
            ),
            _ => (
                "Analysis setup",
                &item.input().channel,
                &item.recording.playback().output,
            ),
        };
        self.table(
            heading,
            [
                (
                    "Path",
                    format!("{} → {}", output.description, input.description),
                ),
                ("Measurement", input.description.clone()),
                ("Reference", "Generated sweep".into()),
            ],
        )
    }

    fn stream(&self, title: &'static str, info: &StreamInfo, samples: usize) -> Div {
        self.table(
            title,
            [
                ("Samples", samples.to_string()),
                ("Channels", info.channels.to_string()),
                ("Format", info.format.clone()),
                (
                    "Buffer",
                    info.buffer_frames
                        .map_or_else(|| "Unspecified".into(), |n| format!("{n} frames")),
                ),
                (
                    "First sample",
                    info.first_sample_time
                        .map_or_else(|| "Unavailable".into(), |t| format!("{t:?}")),
                ),
            ],
        )
    }

    fn table(
        &self,
        title: &'static str,
        rows: impl IntoIterator<Item = (&'static str, String)>,
    ) -> Div {
        let header = details_header()
            .px(px(6.))
            .when(self.stacked, |s| {
                s.h_auto().min_h(px(21.)).whitespace_normal()
            })
            .child(title);
        details_table(header).children(rows.into_iter().enumerate().map(|(i, (label, value))| {
            details_row(i)
                .px(px(6.))
                .when_else(
                    self.stacked,
                    |s| s.flex_col().items_start().py(px(3.)).whitespace_normal(),
                    |s| s.gap(px(5.)),
                )
                .h_auto()
                .min_h(px(19.))
                .child(
                    div()
                        .flex_none()
                        .text_color(rgb(THEME.colors.label))
                        .when(self.stacked, |s| {
                            s.w_full().text_color(rgb(THEME.colors.muted))
                        })
                        .debug_selector(move || label.into())
                        .child(label),
                )
                .child(
                    div()
                        .when_else(
                            self.stacked,
                            |s| s.w_full().font_weight(THEME.font.bold),
                            |s| s.flex_1().min_w_0().text_right(),
                        )
                        .whitespace_normal()
                        .child(value.clone())
                        .debug_selector(move || value),
                )
        }))
    }
}
