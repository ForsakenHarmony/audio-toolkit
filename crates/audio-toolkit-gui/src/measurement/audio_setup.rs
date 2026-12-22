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
use gpui::{div, prelude::*, px, Context, Div, SharedString, Window};
#[cfg(test)]
use tests::discover;

#[derive(Default)]
pub(super) struct Discovery {
    pub(super) hosts: Option<Vec<Host>>,
    scanning: bool,
    pub(super) menu: Option<OpenDropdown>,
}

impl MeasurementWorkspace {
    pub(super) fn hardware_host(&self, devices: Hardware) -> Option<&Host> {
        self.audio.hosts.as_ref()?.get(devices.host)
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
        format!("{name} · {} ▾", Setup::RATES[setup.rate].0).into()
    }

    pub(super) fn ensure_discovered(&mut self, cx: &mut Context<Self>) {
        self.dropdown = None;
        self.audio.menu = None;
        if self.audio.hosts.is_none() && !self.audio.scanning {
            self.refresh(cx);
        }
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        if let Devices::Hardware(_) = self.project.setup.devices {
            self.project
                .setup
                .select_devices(Devices::Hardware(Hardware::default()));
        }
        self.audio = Discovery {
            scanning: true,
            ..Discovery::default()
        };
        let scan = cx.background_spawn(async { discover() });
        cx.spawn(async move |this, cx| {
            let hosts = scan.await;
            let _ = this.update(cx, |this, cx| {
                this.audio.hosts = Some(hosts);
                this.audio.scanning = false;
                cx.notify();
            });
        })
        .detach();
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
            .with_popup_priority(audio_toolkit_shell::title_menu::POPUP_PRIORITY + 1);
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
                        .disabled(self.audio.scanning || self.project.busy())
                        .on_click(cx.listener(|this, _, _, cx| this.refresh(cx))),
                ),
            );
        let Some(hosts) = &self.audio.hosts else {
            return panel.child("Looking for audio devices…");
        };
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
        match setup.devices {
            Devices::Fake(index) => panel
                .child(form.group().child(self.picker(
                    "device",
                    "Audio device",
                    &Setup::DEVICES.map(|(name, _)| name),
                    index,
                    cx,
                    |this, i| this.project.setup.select_devices(Devices::Fake(i)),
                )))
                .when(hosts.is_empty(), |d| d.child("No hardware hosts available")),
            Devices::Hardware(devices) => {
                let Some(host) = self.hardware_host(devices) else {
                    return panel.child("No hardware hosts available");
                };
                panel
                    .child(self.device_fields(host, devices, &form, cx))
                    .child(capabilities::capabilities(
                        host,
                        devices.input,
                        devices.output,
                        &form,
                    ))
            }
        }
    }
}
