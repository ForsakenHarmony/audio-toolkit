use super::{Devices, Hardware, MeasurementWorkspace, Restore, Setup};
use audio_toolkit_project::RoutedChannel;
use audio_toolkit_theme::{ui, THEME};
use audio_toolkit_ui::{button, field, row, Form};
use gpui::{div, prelude::*, Context, Div};

impl MeasurementWorkspace {
    fn restore_candidate(&self) -> Option<Setup> {
        let saved = self.project.routing()?;
        let mut setup = self.project.setup();
        if self.audio.restore != Restore::Review
            || self.audio.pending.is_some()
            || setup.rate_hz() != saved.rate_hz
        {
            return None;
        }
        setup.input = saved.input.channel;
        setup.output = saved.output.channel;
        setup.routing(&self.audio.hosts)?;
        Some(setup)
    }

    pub(super) fn saved_routing(&self, form: &Form, cx: &Context<Self>) -> Div {
        let saved = self.project.routing().unwrap();
        let rate = Setup::rate_index(saved.rate_hz)
            .map(|index| Setup::RATES[index].0.to_owned())
            .unwrap_or_else(|| format!("{} Hz", saved.rate_hz));
        let candidate = self.restore_candidate();
        let source = format!("{} · {rate}", saved.host);
        let status = if self.audio.pending.is_some() {
            "Scanning audio devices…"
        } else if saved.rate_hz != self.project.setup().rate_hz() {
            "Choose the saved project rate or set up manually."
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
                this.project.edit_setup(|setup| {
                    if let Devices::Hardware(devices) = setup.devices {
                        setup.select_devices(Devices::Hardware(Hardware {
                            host: devices.host,
                            ..Hardware::default()
                        }));
                    }
                });
                this.audio.restore = Restore::Active;
                this.remember_route(cx);
                cx.notify();
            }));
        let channel = |id: &'static str, direction: &str, endpoint: &RoutedChannel| {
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
                    .when(candidate.is_none(), |group| {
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
