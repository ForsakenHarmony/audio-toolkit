use super::{Devices, MeasurementWorkspace, Setup};
use audio_toolkit_cpal::devices::channel_count;
use audio_toolkit_shell::title_menu::{Menu, Menus};
use audio_toolkit_theme::ui;
use audio_toolkit_tiling::TileId;
use audio_toolkit_ui::{button, field, Dropdown, Form};
use gpui::{div, prelude::*, relative, Context, Div};

impl MeasurementWorkspace {
    pub(super) fn capture_routing(
        &self,
        tile: TileId,
        form: &Form,
        narrow: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let setup = self.project.setup();
        let menus = self.title.menus.clone();
        let shortcut = button("capture-audio-setup", "")
            .accessibility_label("Audio setup")
            .w(relative(if narrow { 0.5 } else { 0.66 }))
            .px(ui(6.))
            .disabled(self.project.busy())
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .child(self.device_name().to_owned()),
            )
            .child(div().ml(ui(4.)).child("…"))
            .on_click(move |_, window, cx| Menus::set(&menus, Some(Menu::Device), window, cx));
        let group = form
            .group()
            .debug_selector(|| "capture-routing".into())
            .gap(ui(form.gap))
            .child(field("Device", shortcut));
        if let Some(message) = self.audio.routing_prompt() {
            return group.child(div().whitespace_normal().child(message));
        }
        if !setup.supported_rate() {
            return group.child(
                div()
                    .whitespace_normal()
                    .child("Choose a supported project rate in Audio setup."),
            );
        }
        let (inputs, outputs, status) = match setup.devices {
            Devices::Fake(_) => (
                Setup::INPUTS.len() as u16,
                Setup::OUTPUTS.len() as u16,
                None,
            ),
            Devices::Hardware(d) => {
                let Some(host) = self.hardware_host(d) else {
                    return group.child(self.audio.missing_host_message());
                };
                let input = d.input.map(|i| &host.devices[i]);
                let output = d.output.map(|i| &host.devices[i]);
                let rate = setup.rate_hz;
                let status = match (input, output) {
                    _ if super::super::AudioAccess::scanning_hardware(setup, cx) => {
                        Some(div().child("Scanning audio devices…"))
                    }
                    (Some(_), Some(_)) => self.route_error("route-unavailable"),
                    _ => Some(div().child("Choose input and output in Audio setup.")),
                };
                (
                    input.map_or(0, |d| channel_count(&d.input, rate)),
                    output.map_or(0, |d| channel_count(&d.output, rate)),
                    status,
                )
            }
        };
        let group = group
            .child(self.channel_field(
                tile,
                ("input", if narrow { "Input" } else { "Input channel" }),
                inputs,
                setup.input,
                |s, i| s.input = i,
                cx,
            ))
            .child(self.channel_field(
                tile,
                ("output", if narrow { "Output" } else { "Output channel" }),
                outputs,
                setup.output,
                |s, i| s.output = i,
                cx,
            ));
        group.when_some(status, |g, status| {
            g.child(status.whitespace_normal().mt(ui(form.gap)))
        })
    }

    fn channel_field(
        &self,
        tile: TileId,
        (id, label): (&'static str, &'static str),
        count: u16,
        selected: u16,
        choose: fn(&mut Setup, u16),
        cx: &mut Context<Self>,
    ) -> Div {
        if count == 0 {
            return field(label, "—");
        }
        let mut labels: Vec<_> = (1..=count).map(|i| i.to_string()).collect();
        if selected >= count {
            labels.push(format!("{} · Unavailable", selected + 1));
        }
        let names: Vec<_> = labels.iter().map(String::as_str).collect();
        self.choice(
            tile,
            label,
            Dropdown::new(id, label, &names, selected.min(count).into()),
            0.,
            move |setup, index| {
                if index < usize::from(count) {
                    choose(setup, index as u16);
                }
            },
            cx,
        )
    }
}
