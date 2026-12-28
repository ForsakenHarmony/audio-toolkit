use super::SweepItem;
use audio_toolkit_measurement::DuplexConfig;

#[derive(Clone)]
pub struct Report {
    pub summary: String,
    pub details: String,
}

impl SweepItem<'_> {
    pub fn analysis_report(&self, name: &str) -> Option<Report> {
        let error = self.error()?;
        let config = self.recording.config();
        let streams = self.recording.streams();
        let route = route_description(
            config,
            (
                self.recording.playback().output.index,
                &streams.output.device_description,
            ),
            (
                self.input().channel.index,
                &streams.input.device_description,
            ),
        );
        let message = self.failure_message(error);
        let ids = device_ids(config);
        Some(Report {
            summary: Self::analysis_reason(error).into(),
            details: format!("Analyze {name} · {route}\n{message}\n{ids}"),
        })
    }
}

pub(super) fn route_summary(source: &str, rate_hz: u32, output: u16, input: u16) -> String {
    format!(
        "{source} · {} · Out {} → In {}",
        audio_toolkit_plots::format_hz(rate_hz as f32),
        output + 1,
        input + 1,
    )
}

pub(super) fn route_description(
    config: &DuplexConfig,
    (output, output_name): (u16, &str),
    (input, input_name): (u16, &str),
) -> String {
    let route = route_summary(&config.host, config.rate_hz, output, input);
    if config.input_device == config.output_device {
        format!("{route} · {input_name}")
    } else {
        format!("{route} · {output_name} → {input_name}")
    }
}

pub(super) fn device_ids(config: &DuplexConfig) -> String {
    format!(
        "Output device ID {} · Input device ID {}",
        config.output_device, config.input_device
    )
}
