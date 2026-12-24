mod capabilities;
mod pipewire;
mod routing;
#[cfg(test)]
mod tests;

use super::MeasurementWorkspace;
use crate::capture::{Devices, Hardware, Setup};
#[cfg(not(test))]
use audio_toolkit_cpal::devices::discover;
use audio_toolkit_cpal::devices::Host;
use audio_toolkit_theme::THEME;
use audio_toolkit_ui::{button, field, Dropdown, Form, OpenDropdown};
use gpui::{div, prelude::*, px, Context, Div, SharedString, Task, Window};
use std::{future::Future, io, time::Duration};
#[cfg(test)]
use tests::discover;

#[derive(Default)]
pub(super) struct Discovery {
    pub(super) hosts: Vec<Host>,
    result: ScanResult,
    pending: Option<PendingScan>,
    pub(super) menu: Option<OpenDropdown>,
}

#[derive(Default)]
enum ScanResult {
    #[default]
    Idle,
    Complete,
    Failed(String),
}

struct PendingScan {
    _task: Task<()>,
    progress_delay: Option<Task<()>>,
}

impl Discovery {
    pub(super) fn scanning_hardware(&self, setup: Setup) -> bool {
        self.pending.is_some() && matches!(setup.devices, Devices::Hardware(_))
    }

    pub(super) fn missing_host_message(&self) -> &'static str {
        match self.result {
            ScanResult::Failed(_) => "Device scan failed. Retry in Audio setup.",
            _ => "Select an audio host in Audio setup.",
        }
    }
}

impl MeasurementWorkspace {
    pub(super) fn hardware_host(&self, devices: Hardware) -> Option<&Host> {
        self.audio.hosts.get(devices.host)
    }

    pub(super) fn device_name(&self) -> &str {
        match self.project.setup().devices {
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
        let setup = self.project.setup();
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
        if matches!(self.audio.result, ScanResult::Idle) {
            self.refresh(discover(), cx);
        }
    }

    pub(super) fn refresh(
        &mut self,
        discovery: impl Future<Output = io::Result<Vec<Host>>> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        if self.audio.pending.is_some() {
            return;
        }
        self.audio.menu = None;
        self.project.confirm_pipewire(None);
        let scan = cx.background_spawn(discovery);

        // Start immediately, but don't flash a busy state for a fast probe.
        let delay = cx.background_executor().timer(Duration::from_millis(200));
        let progress_delay = cx.spawn(async move |this, cx| {
            delay.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(scan) = &mut this.audio.pending {
                    scan.progress_delay = None;
                    cx.notify();
                }
            });
        });
        let task = cx.spawn(async move |this, cx| {
            let result = scan.await;
            let _ = this.update(cx, |this, cx| {
                // Replace the snapshot and invalidate indices in the same frame.
                this.audio.pending = None;
                if let Devices::Hardware(devices) = this.project.setup().devices {
                    // Host positions can change between scans. Preserve the host
                    // by name or show Unavailable instead of selecting another.
                    let hosts = result.as_deref().unwrap_or_default();
                    let host = this
                        .hardware_host(devices)
                        .and_then(|old| hosts.iter().position(|h| h.name == old.name))
                        .unwrap_or(hosts.len());
                    this.project.edit_setup(|setup| {
                        setup.select_devices(Devices::Hardware(Hardware {
                            host,
                            ..Hardware::default()
                        }))
                    });
                    this.dropdown
                        .take_if(|(_, menu)| matches!(menu.id(), "input" | "output"));
                }
                this.audio
                    .menu
                    .take_if(|menu| !matches!(menu.id(), "project-rate" | "device"));

                this.audio.result = match result {
                    Ok(hosts) => {
                        this.audio.hosts = hosts;
                        ScanResult::Complete
                    }
                    Err(error) => {
                        this.audio.hosts.clear();
                        ScanResult::Failed(format!("Could not scan audio devices: {error}"))
                    }
                };
                cx.notify();
            });
        });
        self.audio.pending = Some(PendingScan {
            _task: task,
            progress_delay: Some(progress_delay),
        });
        cx.notify();
    }

    fn picker(
        &self,
        id: &'static str,
        label: &'static str,
        options: &[&str],
        selected: usize,
        cx: &Context<Self>,
        choose: impl Fn(&mut Setup, &[Host], usize) + Copy + 'static,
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
                move |this, index, _| {
                    this.project
                        .edit_setup(|setup| choose(setup, &this.audio.hosts, index))
                },
            ),
        )
    }

    pub(super) fn audio_setup(&self, window: &Window, cx: &Context<Self>) -> Div {
        let form = Form::for_window(window);
        let setup = self.project.setup();
        let scanning = self
            .audio
            .pending
            .as_ref()
            .is_some_and(|s| s.progress_delay.is_none());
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
                    button("rescan", if scanning { "Scanning…" } else { "Rescan" })
                        .when(scanning, |button| {
                            button.debug_selector(|| "device-scan".into())
                        })
                        .w(px(76.))
                        .disabled(scanning || self.project.busy())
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
                names.push("Unavailable");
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
                move |setup, _, index| {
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
                    setup.select_devices(devices);
                },
            ))
            .child(self.picker(
                "project-rate",
                "Project rate",
                &Setup::RATES.map(|(name, _)| name),
                setup.rate,
                cx,
                |setup, _, index| setup.rate = index,
            ));
        panel = panel.child(settings);
        if let Devices::Fake(index) = setup.devices {
            panel = panel.child(form.group().child(self.picker(
                "device",
                "Audio device",
                &Setup::DEVICES.map(|(name, _)| name),
                index,
                cx,
                |setup, _, i| setup.select_devices(Devices::Fake(i)),
            )));
        }
        match &self.audio.result {
            ScanResult::Failed(error) => {
                return panel.child(
                    div()
                        .debug_selector(|| "device-scan-error".into())
                        .whitespace_normal()
                        .child(error.clone()),
                )
            }
            ScanResult::Complete if hosts.is_empty() => {
                return panel.child("No hardware hosts available")
            }
            _ => {}
        }
        if let Devices::Hardware(devices) = setup.devices {
            if let Some(host) = self.hardware_host(devices) {
                panel = panel
                    .child(self.device_fields(host, devices, &form, cx))
                    .when(host.name == "PipeWire", |panel| {
                        panel.child(self.pipewire_consent(devices, &form, cx))
                    })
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
