mod capabilities;
mod defaults;
mod pipewire;
mod restore;
mod routing;
#[cfg(test)]
mod tests;

use super::{AudioAccess, MeasurementWorkspace};
use crate::capture::{Devices, Hardware, Setup};
#[cfg(not(test))]
use audio_toolkit_cpal::devices::discover;
use audio_toolkit_cpal::devices::Host;
use audio_toolkit_shell::title_menu::AudioSetup;
use audio_toolkit_theme::ui;
use audio_toolkit_ui::{button, field, Dropdown, Form, OpenDropdown};
use gpui::{div, prelude::*, Context, Div, SharedString, Task};
use std::{future::Future, io, time::Duration};
#[cfg(test)]
use tests::discover;

#[derive(Default)]
pub(super) struct Discovery {
    pub(super) hosts: Vec<Host>,
    result: ScanResult,
    restore: Restore,
    pending: Option<PendingScan>,
    pub(super) menu: Option<OpenDropdown>,
}

#[derive(Default)]
enum ScanResult {
    #[default]
    Idle,
    Deferred,
    Complete,
    Failed(String),
}

struct PendingScan {
    progress_delay: Option<Task<()>>,
}

#[derive(Default, PartialEq, Eq)]
enum Restore {
    #[default]
    Active,
    MatchDefault {
        saved_rate_hz: u32,
    },
    Suggest {
        saved_rate_hz: u32,
        chose_device: bool,
    },
}

impl Restore {
    fn saved_rate_hz(&self) -> Option<u32> {
        match *self {
            Self::Active => None,
            Self::MatchDefault { saved_rate_hz } | Self::Suggest { saved_rate_hz, .. } => {
                Some(saved_rate_hz)
            }
        }
    }
}

impl Discovery {
    pub(super) fn routing_pending(&self) -> bool {
        self.restore != Restore::Active
    }

    pub(super) fn routing_prompt(&self) -> Option<&'static str> {
        match self.restore {
            Restore::Active => None,
            Restore::MatchDefault { .. } if matches!(self.result, ScanResult::Deferred) => {
                Some("Waiting to scan audio devices…")
            }
            Restore::MatchDefault { .. } => Some("Scanning audio devices…"),
            Restore::Suggest { .. } => Some("Review saved routing in Audio setup."),
        }
    }

    fn close_hardware_picker(&mut self) {
        self.menu
            .take_if(|menu| !matches!(menu.id(), "project-rate" | "device"));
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
            Devices::Fake(_) => Setup::FAKE_HOST,
            Devices::Hardware(d) if d.input != d.output => {
                self.hardware_host(d).map_or("Hardware", |host| &host.name)
            }
            Devices::Hardware(_) => self.device_name(),
        };
        format!("{name} · {}", Setup::rate_label(setup.rate_hz)).into()
    }

    pub(super) fn audio_access_changed(&mut self, cx: &mut Context<Self>) {
        if matches!(self.audio.result, ScanResult::Deferred) && AudioAccess::can_scan(cx) {
            self.audio.result = ScanResult::Idle;
            self.refresh(discover(), cx);
        }
        cx.notify();
    }

    pub(super) fn ensure_discovered(&mut self, cx: &mut Context<Self>) {
        self.dropdown = None;
        self.audio.menu = None;
        if self.audio.pending.is_none() && matches!(self.audio.result, ScanResult::Idle) {
            if AudioAccess::can_scan(cx) {
                self.refresh(discover(), cx);
            } else {
                self.audio.result = ScanResult::Deferred;
            }
        }
    }

    pub(super) fn refresh(
        &mut self,
        discovery: impl Future<Output = io::Result<Vec<Host>>> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        if self.audio.pending.is_some() || !AudioAccess::can_scan(cx) {
            return;
        }
        self.audio.close_hardware_picker();
        self.project.confirm_pipewire(None);
        AudioAccess::scan_started(cx);
        let scan = cx.background_spawn(discovery);

        // Disable Rescan immediately, but only show “Scanning…” for slow probes.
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
        // The driver can keep probing after its window closes.
        cx.spawn(async move |this, cx| {
            let result = scan.await;
            cx.update(AudioAccess::scan_finished);
            let _ = this.update(cx, |this, cx| {
                // Replace the snapshot and invalidate indices in the same frame.
                this.audio.pending = None;
                if let Devices::Hardware(devices) = this.project.setup().devices {
                    // Host positions can change between scans. Preserve the host
                    // by name or show Unavailable instead of selecting another.
                    let hosts = result.as_deref().unwrap_or_default();
                    let host = this
                        .hardware_host(devices)
                        .map(|host| &host.name)
                        .or_else(|| {
                            // Manual setup may have started before the first scan.
                            this.project
                                .routing()
                                .filter(|_| !this.audio.routing_pending())
                                .map(|route| &route.host)
                        })
                        .and_then(|name| crate::capture::unique_host(name, hosts))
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
                this.audio.close_hardware_picker();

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
                this.match_routing(cx);
                cx.notify();
            });
        })
        .detach();
        self.audio.pending = Some(PendingScan {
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
        choose: impl Fn(&mut Setup, &mut Discovery, usize) + Copy + 'static,
    ) -> Div {
        let dropdown = Dropdown::new(id, label, options, selected)
            .in_popup(audio_toolkit_shell::title_menu::DROPDOWN_PRIORITY);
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
                move |this, index, cx| {
                    this.edit_audio_setup(cx, |setup, audio| choose(setup, audio, index));
                },
            ),
        )
    }

    pub(super) fn audio_fields(&self, form: &Form, cx: &Context<Self>) -> AudioSetup {
        let setup = self.project.setup();
        let scanning = self
            .audio
            .pending
            .as_ref()
            .is_some_and(|s| s.progress_delay.is_none());
        let action = button("rescan", if scanning { "Scanning…" } else { "Rescan" })
            .when(scanning, |button| {
                button.debug_selector(|| "device-scan".into())
            })
            .w(ui(76.))
            .disabled(scanning || self.project.busy() || !AudioAccess::can_scan(cx))
            .on_click(cx.listener(|this, _, _, cx| this.refresh(discover(), cx)));
        AudioSetup {
            fields: self.setup_controls(setup, form, cx),
            action: action.into_any_element(),
        }
    }

    fn setup_controls(&self, setup: Setup, form: &Form, cx: &Context<Self>) -> Div {
        let mut panel = div()
            .flex()
            .flex_col()
            .gap(ui(form.gap))
            .when(matches!(setup.devices, Devices::Hardware(_)), |panel| {
                panel.min_w(ui(320.))
            });
        if let Restore::Suggest { saved_rate_hz, .. } = self.audio.restore {
            panel = panel.child(self.saved_routing(saved_rate_hz, form, cx));
        }
        let hosts = &self.audio.hosts;
        let mut names = vec![Setup::FAKE_HOST];
        names.extend(hosts.iter().map(|h| h.name.as_str()));
        let current = match setup.devices {
            Devices::Fake(_) => 0,
            Devices::Hardware(d) if d.host < hosts.len() => d.host + 1,
            Devices::Hardware(_) => {
                names.push("Unavailable");
                names.len() - 1
            }
        };
        let mut rates = Setup::RATES.map(|(name, _)| name).to_vec();
        let unavailable;
        let rate_index = Setup::rate_index(setup.rate_hz).unwrap_or(rates.len());
        if !setup.supported_rate() {
            unavailable = format!("{} · Unsupported", Setup::rate_label(setup.rate_hz));
            rates.push(&unavailable);
        }
        let mut settings = form
            .group()
            .gap(ui(form.gap))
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
                &rates,
                rate_index,
                cx,
                |setup, _, index| {
                    if let Some(&(_, hz)) = Setup::RATES.get(index) {
                        setup.rate_hz = hz;
                    }
                },
            ));
        if let Devices::Fake(index) = setup.devices {
            settings = settings.child(self.picker(
                "device",
                "Audio device",
                &Setup::DEVICES.map(|(name, _)| name),
                index,
                cx,
                |setup, audio, i| {
                    // Selecting the fallback for an unknown device confirms it
                    // even when the displayed index stays the same.
                    if let Restore::Suggest { chose_device, .. } = &mut audio.restore {
                        *chose_device = true;
                    }
                    setup.select_devices(Devices::Fake(i));
                },
            ));
        }
        panel = panel.child(settings);
        match &self.audio.result {
            ScanResult::Deferred => {
                let message = "Waiting to scan audio devices…";
                return panel.child(
                    div()
                        .id("device-scan-waiting")
                        .debug_selector(|| "device-scan-waiting".into())
                        .role(gpui::Role::Status)
                        .aria_label(message)
                        .child(message),
                );
            }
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
                    .child(self.device_fields(host, devices, form, cx))
                    .when(host.name == "PipeWire", |panel| {
                        panel.child(self.pipewire_consent(devices, form, cx))
                    })
                    .child(capabilities::capabilities(
                        host,
                        devices.input,
                        devices.output,
                        form,
                    ));
            }
        }
        panel
    }
}
