mod capabilities;
mod routing;
#[cfg(test)]
mod tests;

use super::MeasurementWorkspace;
use crate::capture::{Devices, Hardware, Setup};
#[cfg(not(test))]
use audio_toolkit_measurement::devices::discover;
use audio_toolkit_measurement::devices::Host;
use audio_toolkit_theme::THEME;
use audio_toolkit_ui::{button, field, Dropdown, Form, OpenDropdown};
use gpui::{div, prelude::*, px, Context, Div, SharedString, Task, Window};
use std::{future::Future, io};
#[cfg(test)]
use tests::discover;

#[derive(Default)]
pub(super) struct Discovery {
    pub(super) hosts: Vec<Host>,
    scan: Scan,
    pub(super) menu: Option<OpenDropdown>,
}

#[derive(Default)]
enum Scan {
    #[default]
    Idle,
    Pending {
        _task: Task<()>,
    },
    Complete,
    Failed(String),
}

impl Discovery {
    pub(super) fn missing_host_message(&self) -> &'static str {
        match self.scan {
            Scan::Idle | Scan::Pending { .. } => "Looking for audio devices…",
            Scan::Failed(_) => "Device scan failed. Retry in Audio setup.",
            Scan::Complete => "Select an audio host in Audio setup.",
        }
    }
}

impl MeasurementWorkspace {
    pub(super) fn hardware_host(&self, devices: Hardware) -> Option<&Host> {
        self.audio.hosts.get(devices.host)
    }

    pub(super) fn device_name(&self) -> &str {
        match self.project.setup.devices {
            Devices::Fake(index) => Setup::DEVICES[index].0,
            Devices::Hardware(devices) => {
                match (self.hardware_host(devices), devices.input, devices.output) {
                    (Some(host), Some(i), Some(o)) if i == o => &host.devices[i].name,
                    (Some(_), Some(_), Some(_)) => "Separate devices",
                    _ => "Choose devices",
                }
            }
        }
    }

    pub(super) fn device_summary(&self) -> SharedString {
        let setup = self.project.setup;
        let name = match setup.devices {
            Devices::Fake(_) => "Fake audio",
            Devices::Hardware(d) if d.input != d.output => {
                self.hardware_host(d).map_or("Hardware", |host| &host.name)
            }
            Devices::Hardware(_) => self.device_name(),
        };
        format!("{name} · {}", Setup::RATES[setup.rate].0).into()
    }

    pub(super) fn ensure_discovered(&mut self, cx: &mut Context<Self>) {
        self.dropdown = None;
        self.audio.menu = None;
        if matches!(self.audio.scan, Scan::Idle) {
            self.refresh(discover(), cx);
        }
    }

    pub(super) fn refresh(
        &mut self,
        discovery: impl Future<Output = io::Result<Vec<Host>>> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        if matches!(self.audio.scan, Scan::Pending { .. }) {
            return;
        }
        if let Devices::Hardware(_) = self.project.setup.devices {
            self.project
                .setup
                .select_devices(Devices::Hardware(Hardware::default()));
        }
        self.audio.menu = None;
        self.audio.hosts.clear();
        let scan = cx.background_spawn(discovery);
        let task = cx.spawn(async move |this, cx| {
            let result = scan.await;
            let _ = this.update(cx, |this, cx| {
                this.audio.scan = match result {
                    Ok(hosts) => {
                        this.audio.hosts = hosts;
                        Scan::Complete
                    }
                    Err(error) => Scan::Failed(format!("Could not scan audio devices: {error}")),
                };
                cx.notify();
            });
        });
        self.audio.scan = Scan::Pending { _task: task };
        cx.notify();
    }

    fn picker(
        &self,
        id: &'static str,
        label: &'static str,
        options: &[&str],
        selected: usize,
        cx: &Context<Self>,
        choose: impl Fn(&mut Self, usize) + Copy + 'static,
    ) -> Div {
        let dropdown = Dropdown::new(id, label, options, selected)
            .with_popup_priority(audio_toolkit_shell::title_menu::DROPDOWN_PRIORITY);
        if self.project.busy() {
            return field(label, dropdown.value().to_owned());
        }
        field(
            label,
            dropdown.render(
                dropdown.field_trigger(0.61),
                self.audio.menu.as_ref(),
                cx,
                |this, menu| this.audio.menu = menu,
                move |this, index, _| choose(this, index),
            ),
        )
    }

    pub(super) fn audio_setup(&self, window: &Window, cx: &Context<Self>) -> Div {
        let form = Form::for_window(window);
        let setup = self.project.setup;
        let mut panel = div()
            .debug_selector(|| "audio-setup".into())
            .flex()
            .flex_col()
            .w(px(334.))
            .px(px(3.))
            .pb(px(3.))
            .gap(px(form.gap))
            .text_size(px(THEME.font.body))
            .line_height(px(THEME.font.body_line))
            .child(
                form.heading("Audio setup").child(
                    button("rescan", "Rescan")
                        .w(px(61.))
                        .disabled(
                            matches!(self.audio.scan, Scan::Pending { .. }) || self.project.busy(),
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.refresh(discover(), cx))),
                ),
            );
        let hosts = &self.audio.hosts;
        let mut names = vec!["Fake audio"];
        names.extend(hosts.iter().map(|h| h.name.as_str()));
        let current = match setup.devices {
            Devices::Fake(_) => 0,
            Devices::Hardware(d) if d.host < hosts.len() => d.host + 1,
            Devices::Hardware(_) => {
                names.push(match self.audio.scan {
                    Scan::Pending { .. } => "Scanning…",
                    _ => "Unavailable",
                });
                names.len() - 1
            }
        };
        let settings = form
            .group()
            .gap(px(form.gap))
            .child(self.picker(
                "audio-host",
                "Host",
                &names,
                current,
                cx,
                move |this, index| {
                    if index == current {
                        return;
                    }
                    let devices = match index {
                        0 => Devices::Fake(0),
                        _ => Devices::Hardware(Hardware {
                            host: index - 1,
                            ..Hardware::default()
                        }),
                    };
                    this.project.setup.select_devices(devices);
                },
            ))
            .child(self.picker(
                "project-rate",
                "Project rate",
                &Setup::RATES.map(|(name, _)| name),
                setup.rate,
                cx,
                |this, index| this.project.setup.rate = index,
            ));
        panel = panel.child(settings);
        if let Devices::Fake(index) = setup.devices {
            panel = panel.child(form.group().child(self.picker(
                "device",
                "Audio device",
                &Setup::DEVICES.map(|(name, _)| name),
                index,
                cx,
                |this, i| this.project.setup.select_devices(Devices::Fake(i)),
            )));
        }
        match &self.audio.scan {
            Scan::Idle | Scan::Pending { .. } => {
                return panel.child(
                    div()
                        .debug_selector(|| "device-scan".into())
                        .child(self.audio.missing_host_message()),
                )
            }
            Scan::Failed(error) => {
                return panel.child(
                    div()
                        .debug_selector(|| "device-scan-error".into())
                        .whitespace_normal()
                        .child(error.clone()),
                )
            }
            Scan::Complete if hosts.is_empty() => {
                return panel.child("No hardware hosts available")
            }
            Scan::Complete => {}
        }
        if let Devices::Hardware(devices) = setup.devices {
            if let Some(host) = self.hardware_host(devices) {
                panel = panel
                    .child(self.device_fields(host, devices, &form, cx))
                    .child(capabilities::capabilities(
                        host,
                        devices.input,
                        devices.output,
                        &form,
                    ));
            }
        }
        panel
    }
}
