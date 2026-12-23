use audio_toolkit_cpal::devices::{Capabilities, Device, Host};
use audio_toolkit_measurement::RequiredChannels;
use audio_toolkit_theme::THEME;
use audio_toolkit_ui::{field, switch, Form};
use gpui::{div, prelude::*, px, rgb, Context, Div};

use super::{Devices, Hardware, MeasurementWorkspace};

#[derive(Clone, Copy)]
enum Direction {
    Shared,
    Input,
    Output,
}

impl Direction {
    fn devices(self, host: &Host) -> impl Iterator<Item = (usize, &Device)> {
        host.devices
            .iter()
            .enumerate()
            .filter(move |(_, device)| self.supports(device))
    }

    fn supports(self, device: &Device) -> bool {
        let available = |caps: &Capabilities| caps.as_ref().is_ok_and(|ranges| !ranges.is_empty());
        match self {
            Self::Shared => available(&device.input) && available(&device.output),
            Self::Input => available(&device.input),
            Self::Output => available(&device.output),
        }
    }
}

impl MeasurementWorkspace {
    pub(super) fn device_fields(
        &self,
        host: &Host,
        devices: Hardware,
        form: &Form,
        cx: &Context<Self>,
    ) -> Div {
        let shared = Direction::Shared.devices(host).next().is_some();
        let mut group = form.group().gap(px(form.gap));
        if shared
            && (Direction::Input.devices(host).count() > 1
                || Direction::Output.devices(host).count() > 1)
        {
            let toggle = cx.listener(move |this, _, _, cx| {
                this.project
                    .setup
                    .select_devices(Devices::Hardware(Hardware {
                        host: devices.host,
                        separate: !devices.separate,
                        ..Hardware::default()
                    }));
                cx.notify();
            });
            group = group.child(field(
                "Separate entries",
                switch("separate", "Separate entries", devices.separate)
                    .on_change(move |_, event, window, cx| toggle(event, window, cx)),
            ));
        }
        if host.devices.is_empty() {
            return group.child("No devices found");
        }
        if shared && !devices.separate {
            group = group.child(self.device(host, devices, Direction::Shared, cx));
        } else {
            group = group
                .child(self.device(host, devices, Direction::Input, cx))
                .child(self.device(host, devices, Direction::Output, cx));
        }
        if host.name == "WASAPI" {
            group = group.children(self.route_error(host, devices, "setup-route-error"));
        }
        group
    }

    pub(in crate::measurement) fn route_error(
        &self,
        host: &Host,
        devices: Hardware,
        selector: &'static str,
    ) -> Option<Div> {
        let setup = self.project.setup;
        let channels = RequiredChannels {
            highest_input: setup.input,
            highest_output: setup.output,
        };
        let input = &host.devices[devices.input?];
        let output = &host.devices[devices.output?];
        let error = host
            .route(&input.id, &output.id, setup.rate_hz(), channels)
            .err()?;
        Some(
            div()
                .debug_selector(move || selector.into())
                .whitespace_normal()
                .text_color(rgb(THEME.colors.accent))
                .child(error.to_string()),
        )
    }

    fn device(
        &self,
        host: &Host,
        devices: Hardware,
        direction: Direction,
        cx: &Context<Self>,
    ) -> Div {
        let (id, label, selected) = match direction {
            Direction::Shared => ("shared-device", "Audio device", devices.input),
            Direction::Input => ("input-device", "Input device", devices.input),
            Direction::Output => ("output-device", "Output device", devices.output),
        };
        let mut labels = vec!["Choose…".to_string()];
        let mut current = 0;
        for (i, device) in direction.devices(host) {
            if Some(i) == selected {
                current = labels.len();
            }
            labels.push(
                if host
                    .devices
                    .iter()
                    .any(|d| d.name == device.name && d.id != device.id)
                {
                    format!("{} · {}", device.name, device.id)
                } else {
                    device.name.clone()
                },
            );
        }
        if labels.len() == 1 {
            return field(label, "None available");
        }
        let names: Vec<_> = labels.iter().map(String::as_str).collect();
        self.picker(id, label, &names, current, cx, move |this, index| {
            if index == current {
                return;
            }
            let Some(host) = this.hardware_host(devices) else {
                return;
            };
            let device = index
                .checked_sub(1)
                .and_then(|i| direction.devices(host).nth(i).map(|(i, _)| i));
            let next = match direction {
                Direction::Shared => Hardware {
                    input: device,
                    output: device,
                    ..devices
                },
                Direction::Input => Hardware {
                    input: device,
                    ..devices
                },
                Direction::Output => Hardware {
                    output: device,
                    ..devices
                },
            };
            this.project.setup.select_devices(Devices::Hardware(next));
        })
    }
}
