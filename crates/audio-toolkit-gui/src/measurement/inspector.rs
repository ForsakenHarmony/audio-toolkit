mod details;
pub(super) use details::Details;

use super::MeasurementWorkspace;
use crate::capture::{Analysis, SweepItem};
use audio_toolkit_analysis::{AnalysisError, ChannelRole};
use audio_toolkit_measurement::{Channel, StreamInfo, Sweep};
use audio_toolkit_theme::{ui, THEME};
use audio_toolkit_ui::{details_header, details_row, details_table, form_body, tooltip_label};
use gpui::{div, prelude::*, rgb, Div};

impl MeasurementWorkspace {
    pub(super) fn inspector(
        &self,
        tile: audio_toolkit_tiling::TileId,
        width: f32,
        cx: &mut gpui::Context<Self>,
    ) -> impl IntoElement {
        let fields = InspectorFields {
            stacked: width < 190.,
        };
        let body = form_body().text_size(ui(THEME.font.compact));
        let Some(index) = self.project.selection() else {
            return body
                .text_color(rgb(THEME.colors.muted))
                .child("Select a sweep to inspect its recording.")
                .whitespace_normal()
                .into_any_element();
        };
        let item = self.project.sweep(index);
        let recording = item.recording;
        let playback = recording.playback();
        let input = item.input();
        let streams = recording.streams();
        let settings = playback.sweep.settings();
        let rate = streams.input.rate_hz;
        let scroll_id = if matches!(item.analysis(), Analysis::Failed(_)) {
            "failed-recording"
        } else {
            "recording"
        };
        let pipewire = recording.config().host == "PipeWire";
        let captured = jiff::Timestamp::try_from(item.captured_at)
            .map(|t| t.strftime("%Y-%m-%d %H:%M:%S UTC").to_string())
            .unwrap_or_else(|_| "Unavailable".into());
        let recording_fields = fields
            .table(
                "Recording",
                [
                    ("Captured", captured),
                    (
                        if pipewire {
                            "Stream rate"
                        } else {
                            "Actual rate"
                        },
                        audio_toolkit_plots::format_hz(rate as f32),
                    ),
                    ("Host", recording.config().host.clone()),
                    ("Input device", streams.input.device_description.clone()),
                    ("Input channel", channel_label("Input", &input.channel)),
                ],
            )
            .when(pipewire, |table| {
                table.child(
                    div()
                        .debug_selector(|| "pipewire-warning".into())
                        .px(ui(6.))
                        .py(ui(2.))
                        .whitespace_normal()
                        .text_color(rgb(THEME.plot.reference))
                        .child("Unverified PipeWire route"),
                )
            })
            .when(input.reached_full_scale, |table| {
                table.child(tooltip_label(
                    "clipping-warning",
                    div()
                        .px(ui(6.))
                        .py(ui(2.))
                        .text_right()
                        .whitespace_normal()
                        .text_color(rgb(THEME.plot.reference))
                        .child("⚠ Possible input clipping"),
                    super::CLIPPING_TOOLTIP,
                ))
            })
            .child(fields.field(
                5,
                "Output device",
                streams.output.device_description.clone(),
            ))
            .child(fields.field(
                6,
                "Output channel",
                channel_label("Output", &playback.output),
            ));
        body.id((scroll_id, index))
            .pb(ui(19.))
            .child(self.measurement_details(tile, &item, &fields, cx))
            .child(recording_fields)
            .child(fields.analysis(&item))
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
            .child(fields.stream(
                "Input stream",
                &streams.input,
                input.samples.len(),
                pipewire,
            ))
            .child(fields.stream(
                "Output stream",
                &streams.output,
                playback.samples.len(),
                pipewire,
            ))
            .when_some(streams.minimum_round_trip_frames, |s, frames| {
                s.child(fields.table("Timing", [("Min. round trip", format!("{frames} frames"))]))
            })
            .map(audio_toolkit_ui::scrollable_form_body)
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
        let (input, output) = match item.analysis() {
            Analysis::Complete(m) => (
                m.channel(ChannelRole::Measurement),
                m.channel(ChannelRole::Reference),
            ),
            _ => (&item.input().channel, &item.recording.playback().output),
        };
        let table = match item.analysis() {
            Analysis::Failed(error) => {
                let short = matches!(error, AnalysisError::Truncated);
                let header = self
                    .header("Analysis")
                    .justify_between()
                    .when(self.stacked, |s| s.flex_col().items_start())
                    .child(div().text_color(rgb(THEME.plot.reference)).child(if short {
                        "Short tail"
                    } else {
                        "Failed"
                    }));
                let mut table = details_table(header);
                if short {
                    let tail = item.recording.playback().sweep.settings().tail;
                    table = table.child(self.field(
                        0,
                        "Recorded tail",
                        format!("{} ms", tail.as_millis()),
                    ));
                }
                table.child(
                    div()
                        .id("analysis-error")
                        .role(gpui::Role::Alert)
                        .debug_selector(|| "analysis-error".into())
                        .whitespace_normal()
                        .px(ui(6.))
                        .py(ui(4.))
                        .text_color(rgb(THEME.colors.label))
                        .child(item.failure_message(error)),
                )
            }
            Analysis::Pending => details_table(self.header("Analysis setup")),
            Analysis::Complete(_) => details_table(self.header("Analysis")),
        };
        table.children(self.rows([
            (
                "Path",
                format!("{} → {}", output.description, input.description),
            ),
            ("Measurement", input.description.clone()),
            ("Reference", "Generated sweep".into()),
        ]))
    }

    fn stream(
        &self,
        title: &'static str,
        info: &StreamInfo,
        samples: usize,
        pipewire: bool,
    ) -> Div {
        self.table(
            title,
            [
                ("Samples", samples.to_string()),
                ("Channels", info.channels.to_string()),
                ("Format", info.format.clone()),
                (
                    if pipewire {
                        "Requested buffer"
                    } else {
                        "Buffer"
                    },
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
        details_table(self.header(title)).children(self.rows(rows))
    }

    fn header(&self, title: &'static str) -> Div {
        details_header()
            .px(ui(6.))
            .when(self.stacked, |s| {
                s.h_auto().min_h(ui(21.)).whitespace_normal()
            })
            .child(title)
    }

    fn rows<'a>(
        &'a self,
        rows: impl IntoIterator<Item = (&'static str, String)> + 'a,
    ) -> impl Iterator<Item = Div> + 'a {
        rows.into_iter()
            .enumerate()
            .map(|(i, (label, value))| self.field(i, label, value))
    }

    fn field(&self, i: usize, label: &'static str, value: String) -> Div {
        details_row(i)
            .px(ui(6.))
            .when_else(
                self.stacked,
                |s| s.flex_col().items_start().py(ui(3.)).whitespace_normal(),
                |s| s.gap(ui(5.)),
            )
            .h_auto()
            .min_h(ui(19.))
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
    }
}
