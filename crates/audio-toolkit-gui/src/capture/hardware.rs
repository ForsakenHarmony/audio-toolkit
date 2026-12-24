use super::{Failure, Report, Setup};
use audio_toolkit_cpal::devices::{Host, Route, RouteError};
use audio_toolkit_measurement::{
    Channel, RequiredChannels, SweepCapture, SweepCaptureSettings, SweepRecording,
};
use std::sync::Arc;

pub struct SelectedRoute<'a> {
    pub(super) route: Route,
    input: &'a str,
    output: &'a str,
}

impl Setup {
    pub fn route(self, hosts: &[Host]) -> Result<Route, RouteError> {
        self.selected_route(hosts).map(|selection| selection.route)
    }

    pub(super) fn selected_route(self, hosts: &[Host]) -> Result<SelectedRoute<'_>, RouteError> {
        let super::Devices::Hardware(devices) = self.devices else {
            return Err(RouteError::Device("Hardware"));
        };
        let host = hosts.get(devices.host).ok_or(RouteError::Device("Host"))?;
        let device = |index: Option<usize>, direction| {
            index
                .and_then(|i| host.devices.get(i))
                .ok_or(RouteError::Device(direction))
        };
        let input = device(devices.input, "Input")?;
        let output = device(devices.output, "Output")?;
        let route = host.route(
            &input.id,
            &output.id,
            self.rate_hz(),
            RequiredChannels {
                highest_input: self.input,
                highest_output: self.output,
            },
        )?;
        Ok(SelectedRoute {
            route,
            input: &input.name,
            output: &output.name,
        })
    }
}

impl Report {
    pub(crate) fn hardware(context: &str, cause: audio_toolkit_cpal::CpalError) -> Self {
        Self {
            summary: format!("{} · {context}", cause.failure.summary()),
            details: Some(format!("{context}\n{cause}")),
        }
    }
}

pub struct Job {
    pub(super) capture: SweepCapture,
    route: Route,
    context: String,
    #[cfg(test)]
    input: super::FakeInput,
}

impl Job {
    pub(super) fn new(setup: Setup, selection: SelectedRoute<'_>) -> Self {
        let SelectedRoute {
            route,
            input,
            output,
        } = selection;
        let path = if route.config.input_device == route.config.output_device {
            input.to_owned()
        } else {
            format!("{output} → {input}")
        };
        let context = format!("{} · {path}", setup.route_summary(&route.config.host));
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
        Self {
            capture,
            route,
            context,
            #[cfg(test)]
            input: Default::default(),
        }
    }

    #[cfg(test)]
    pub(super) fn with_input(mut self, input: super::FakeInput) -> Self {
        self.input = input;
        self
    }

    pub(super) fn run(
        self,
        _wait: impl Fn(std::time::Duration) + Copy,
    ) -> Result<Arc<SweepRecording>, Failure> {
        let context = self.context;
        // The coordinator can reject a sweep without producing a CPAL error.
        // Keep the selected IDs before the backend takes ownership of the route.
        let config = &self.route.config;
        let device_ids = format!(
            "Output device ID {} · Input device ID {}",
            config.output_device, config.input_device
        );
        #[cfg(not(test))]
        let result = self
            .capture
            .run(&mut audio_toolkit_cpal::CpalBackend::with_route(self.route));
        #[cfg(test)]
        let result = super::fake::Job::test_cable(self.capture, self.route)
            .with_input(self.input)
            .run(_wait);
        result.map_err(|error| {
            Failure::from_capture(error, &context, Some(&device_ids), |cause| {
                #[cfg(test)]
                let cause = super::fake::cable_failure(cause, &device_ids);
                Report::hardware(&context, cause)
            })
        })
    }
}
