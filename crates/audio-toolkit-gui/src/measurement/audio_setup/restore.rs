use super::{Devices, Hardware, MeasurementWorkspace, Restore, Setup};
use audio_toolkit_project::RoutedChannel;
use audio_toolkit_theme::{ui, THEME};
use audio_toolkit_ui::{button, field, row, Form};
use gpui::{div, prelude::*, Context, Div};

impl MeasurementWorkspace {
    fn chose_device(&self) -> bool {
        matches!(
            self.audio.restore,
            Restore::Suggest {
                chose_device: true,
                ..
            }
        )
    }

    fn waiting_for_devices(&self) -> bool {
        matches!(self.project.setup().devices, Devices::Hardware(_))
            && (self.audio.pending.is_some()
                || matches!(self.audio.result, super::ScanResult::Deferred))
    }

    fn restore_candidate(&self) -> Option<Setup> {
        let saved = self.project.routing()?;
        let mut setup = self.project.setup();
        if !setup.supported_rate()
            || self.waiting_for_devices()
            || setup.rate_hz != self.audio.restore.saved_rate_hz()?
        {
            return None;
        }
        setup.input = saved.input.as_ref()?.channel;
        setup.output = saved.output.as_ref()?.channel;
        match setup.devices {
            Devices::Hardware(_) => {
                setup.route(&self.audio.hosts).ok()?;
            }
            Devices::Fake(_) => {
                let route = setup.routing(&[])?;
                if route != *saved && !self.chose_device() {
                    return None;
                }
            }
        }
        Some(setup)
    }

    pub(super) fn saved_routing(&self, saved_rate: u32, form: &Form, cx: &Context<Self>) -> Div {
        let saved = self.project.routing().unwrap();
        let rate = Setup::rate_label(saved_rate);
        let candidate = self.restore_candidate();
        let source = format!("{} · {rate}", saved.host);
        let status = if self.waiting_for_devices() {
            "Scanning audio devices…"
        } else if saved.input.is_none() || saved.output.is_none() {
            "The saved route is incomplete. Set up manually to choose devices."
        } else if Setup::rate_index(saved_rate).is_none() {
            "The saved rate is unsupported. Set up manually to choose another rate."
        } else if saved_rate != self.project.setup().rate_hz {
            "Choose the saved project rate or set up manually."
        } else if matches!(self.project.setup().devices, Devices::Fake(_)) {
            "Select a fake device or set up manually."
        } else {
            "Choose devices that support the saved channels and rate."
        };
        let apply = button("restore-routing", "Restore routing")
            .px(ui(7.))
            .disabled(candidate.is_none())
            .on_click(cx.listener(|this, _, _, cx| {
                if let Some(setup) = this.restore_candidate() {
                    this.project.edit_setup(|current| *current = setup);
                    this.audio.restore = Restore::Active;
                    this.remember_route(cx);
                    cx.notify();
                }
            }));
        let manual = button("manual-routing", "Set up manually")
            .px(ui(7.))
            .on_click(cx.listener(|this, _, _, cx| {
                let chose_device = this.chose_device();
                this.project.edit_setup(|setup| {
                    if let Devices::Hardware(devices) = setup.devices {
                        setup.select_devices(Devices::Hardware(Hardware {
                            host: devices.host,
                            ..Hardware::default()
                        }));
                    } else {
                        if !chose_device {
                            setup.select_devices(Devices::default());
                        }
                        setup.input = 0;
                        setup.output = 0;
                    }
                });
                this.audio.restore = Restore::Active;
                let setup = this.project.setup();
                if chose_device && matches!(setup.devices, Devices::Fake(_)) {
                    this.remember_route(cx);
                } else if let Some(route) = setup.routing(&this.audio.hosts) {
                    this.project.set_routing(route);
                } else {
                    // The saved host may still be waiting for its first scan.
                    this.project.clear_routed_devices();
                }
                cx.notify();
            }));
        let channel = |id: &'static str, direction: &str, endpoint: &Option<RoutedChannel>| {
            let Some(endpoint) = endpoint else {
                return field(direction.to_owned(), "Unassigned");
            };
            let label = format!("{direction} {}", u32::from(endpoint.channel) + 1);
            let details = format!(
                "{label} · {} · {}",
                endpoint.device_name, endpoint.device_id
            );
            field(
                label,
                div()
                    .id(id)
                    .role(gpui::Role::Label)
                    .aria_label(details.clone())
                    .max_w(ui(210.))
                    .truncate()
                    .child(endpoint.device_name.clone())
                    .tooltip(audio_toolkit_ui::tooltip(id, details)),
            )
        };
        div()
            .flex()
            .flex_col()
            .gap(ui(form.gap))
            .debug_selector(|| "saved-routing".into())
            .child(
                form.heading("Saved routing").child(
                    div()
                        .id("saved-host")
                        .role(gpui::Role::Label)
                        .max_w(ui(210.))
                        .truncate()
                        .aria_label(source.clone())
                        .child(source),
                ),
            )
            .child(
                form.group()
                    .gap(ui(form.gap))
                    .child(channel("saved-input", "Input", &saved.input))
                    .child(channel("saved-output", "Output", &saved.output))
                    .when(
                        candidate.is_none()
                            && !(self.waiting_for_devices()
                                && matches!(self.audio.result, super::ScanResult::Deferred)),
                        |group| {
                            group.child(
                                div()
                                    .id("restore-status")
                                    .role(gpui::Role::Status)
                                    .aria_label(status)
                                    .text_color(gpui::rgb(THEME.colors.accent))
                                    .whitespace_normal()
                                    .child(status),
                            )
                        },
                    ),
            )
            .child(row().justify_between().child(manual).child(apply))
            .child(form.heading("Available devices"))
    }
}
