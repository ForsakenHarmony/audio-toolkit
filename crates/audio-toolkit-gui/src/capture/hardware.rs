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

    pub(super) fn run(self) -> Result<Arc<SweepRecording>, Failure> {
        let config = &self.route.config;
        let context = format!(
            "{} · {} Hz · Out {} → In {}",
            config.host,
            config.rate_hz,
            self.route.channels.highest_output + 1,
            self.route.channels.highest_input + 1
        );
        self.capture
            .run(&mut backend(self.route))
            .map_err(|error| Failure::from_capture(error, &context, |cause| cause.to_string()))
    }
}

#[cfg(not(test))]
fn backend(route: Route) -> audio_toolkit_cpal::CpalBackend {
    audio_toolkit_cpal::CpalBackend::with_route(route)
}

// Replace only the transport. A fixed cable makes incorrect routing observable.
#[cfg(test)]
fn backend(route: Route) -> audio_toolkit_measurement::FakeBackend {
    use audio_toolkit_measurement::{FakeBackend, FakeConnection};
    FakeBackend {
        config: route.config,
        input_channels: route.input.channels(),
        output_channels: route.output.channels(),
        connections: if route.input.channels() >= 2 && route.output.channels() >= 3 {
            vec![FakeConnection {
                output: 2,
                input: 1,
                delay_frames: 441,
                impulse: vec![1.],
            }]
        } else {
            vec![]
        },
    }
}
