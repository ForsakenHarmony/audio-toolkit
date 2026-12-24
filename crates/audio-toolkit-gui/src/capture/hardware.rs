use super::{Failure, Setup};
use audio_toolkit_cpal::devices::{Host, Route, RouteError};
use audio_toolkit_measurement::{
    Channel, RequiredChannels, SweepCapture, SweepCaptureSettings, SweepRecording,
};
use std::sync::Arc;

impl Setup {
    pub fn route(self, hosts: &[Host]) -> Result<Route, RouteError> {
        let super::Devices::Hardware(devices) = self.devices else {
            return Err(RouteError::Device("Hardware"));
        };
        let host = hosts.get(devices.host).ok_or(RouteError::Device("Host"))?;
        let device = |index: Option<usize>, direction| {
            index
                .and_then(|i| host.devices.get(i))
                .map(|d| d.id.as_str())
                .ok_or(RouteError::Device(direction))
        };
        host.route(
            device(devices.input, "Input")?,
            device(devices.output, "Output")?,
            self.rate_hz(),
            RequiredChannels {
                highest_input: self.input,
                highest_output: self.output,
            },
        )
    }
}

pub struct Job {
    pub(super) capture: SweepCapture,
    route: Route,
}

impl Job {
    pub(super) fn new(setup: Setup, route: Route) -> Self {
        let channel = |direction, index: u16| Channel {
            description: format!("{direction} {}", index + 1),
            index,
        };
        let capture = SweepCapture::new(SweepCaptureSettings {
            stream: route.config.clone(),
            output: channel("Output", setup.output),
            inputs: vec![channel("Input", setup.input)],
            sweep: setup.sweep,
        });
        Self { capture, route }
    }

    pub(super) fn run(
        self,
        _wait: impl Fn(std::time::Duration) + Copy,
    ) -> Result<Arc<SweepRecording>, Failure> {
        let config = &self.route.config;
        let context = format!(
            "{} · {} Hz · {} Out {} → {} In {}",
            config.host,
            config.rate_hz,
            config.output_device,
            self.route.channels.highest_output + 1,
            config.input_device,
            self.route.channels.highest_input + 1
        );
        #[cfg(not(test))]
        let result = self
            .capture
            .run(&mut audio_toolkit_cpal::CpalBackend::with_route(self.route));
        #[cfg(test)]
        let result = super::fake::Job::test_cable(self.capture, self.route).run(_wait);
        result.map_err(|error| Failure::from_capture(error, &context, |cause| cause.to_string()))
    }
}
