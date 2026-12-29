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

    fn restore_candidate(&self) -> Result<Setup, &'static str> {
        const INCOMPLETE: &str =
            "The saved route is incomplete. Set up manually to choose devices.";
        const INCOMPATIBLE: &str = "Choose devices that support the saved channels and rate.";

        if self.waiting_for_devices() {
            return Err("Scanning audio devices…");
        }
        let saved = self.project.routing().ok_or(INCOMPLETE)?;
        let mut setup = self.project.setup();
        setup.input = saved.input.as_ref().ok_or(INCOMPLETE)?.channel;
        setup.output = saved.output.as_ref().ok_or(INCOMPLETE)?.channel;
        let saved_rate = self.audio.restore.saved_rate_hz().ok_or(INCOMPLETE)?;
        if Setup::rate_index(saved_rate).is_none() {
            return Err("The saved rate is unsupported. Set up manually to choose another rate.");
        }
        if setup.rate_hz != saved_rate {
            return Err("Choose the saved project rate or set up manually.");
        }

        match setup.devices {
            Devices::Hardware(_) => {
                setup.route(&self.audio.hosts).map_err(|_| INCOMPATIBLE)?;
            }
            Devices::Fake(_) => {
                let route = setup.routing(&[]).ok_or(INCOMPATIBLE)?;
                if route != *saved && !self.chose_device() {
                    return Err("Select a fake device or set up manually.");
                }
            }
        }
        Ok(setup)
    }

    pub(super) fn saved_routing(&self, saved_rate: u32, form: &Form, cx: &Context<Self>) -> Div {
        let saved = self.project.routing().unwrap();
        let rate = Setup::rate_label(saved_rate);
        let candidate = self.restore_candidate();
        let source = format!("{} · {rate}", saved.host);
        let status = candidate.err().filter(|_| {
            !(self.waiting_for_devices()
                && matches!(self.audio.result, super::ScanResult::Deferred))
        });
        let apply = button("restore-routing", "Restore routing")
            .px(ui(7.))
            .disabled(candidate.is_err())
            .on_click(cx.listener(|this, _, _, cx| {
                if let Ok(setup) = this.restore_candidate() {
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
                    .when_some(status, |group, status| {
                        group.child(
                            div()
                                .id("restore-status")
                                .role(gpui::Role::Status)
                                .aria_label(status)
                                .text_color(gpui::rgb(THEME.colors.accent))
                                .whitespace_normal()
                                .child(status),
                        )
                    }),
            )
            .child(row().justify_between().child(manual).child(apply))
            .child(form.heading("Available devices"))
    }
}
