use super::{sweep_name, waveform::Waveform};
use audio_toolkit_measurement::SweepRecording;
use audio_toolkit_theme::{ui, THEME};
use audio_toolkit_ui::{preview_popover, row};
use gpui::{div, prelude::*, rgb, App, Window};
use std::sync::Arc;

#[derive(IntoElement)]
pub(super) struct RecordingPreview<F: Fn(&bool, &mut Window, &mut App) + 'static> {
    pub on_open_change: F,
    pub index: usize,
    pub disabled: bool,
    pub recording: Arc<SweepRecording>,
    pub message: String,
    pub width: f32,
}

impl<F: Fn(&bool, &mut Window, &mut App) + 'static> RenderOnce for RecordingPreview<F> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let input = &self.recording.inputs()[0];
        let waveform = window.use_keyed_state(("waveform", self.index), cx, |_, _| {
            Waveform::new(&input.samples)
        });
        let waveform = waveform.read(cx).clone();
        let seconds = input.samples.len() as f64 / self.recording.streams().input.rate_hz as f64;
        let title = format!(
            "{} · Input {}",
            sweep_name(self.index),
            input.channel.index + 1
        );
        let preview = div()
            .debug_selector(|| "recording-preview".into())
            .flex()
            .flex_col()
            .gap(ui(4.))
            .text_size(ui(THEME.font.compact))
            .text_color(rgb(THEME.colors.label))
            .child(
                div()
                    .h(ui(51.))
                    .bg(rgb(THEME.colors.base))
                    .child(waveform.clone().plot()),
            )
            .child(
                row()
                    .justify_between()
                    .child("0 s")
                    .child("Peak normalized")
                    .child(format!("{seconds:.3} s")),
            )
            .child(div().whitespace_normal().child(self.message));
        preview_popover(
            ("preview", self.index),
            self.width,
            self.disabled,
            waveform.plot(),
            title,
            preview,
            self.on_open_change,
        )
    }
}
