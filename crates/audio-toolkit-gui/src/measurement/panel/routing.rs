use super::{Devices, MeasurementWorkspace, Setup};
use audio_toolkit_measurement::{devices::channel_count, RequiredChannels};
use audio_toolkit_shell::title_menu::{Menu, Menus};
use audio_toolkit_theme::THEME;
use audio_toolkit_tiling::TileId;
use audio_toolkit_ui::{button, field, Dropdown, Form};
use gpui::{div, prelude::*, px, relative, rgb, Context, Div};

impl MeasurementWorkspace {
    pub(super) fn capture_routing(&self, tile: TileId, form: &Form, cx: &mut Context<Self>) -> Div {
        let setup = self.project.setup;
        let menus = self.title.menus.clone();
        let shortcut = button("capture-audio-setup", "")
            .accessibility_label("Audio setup")
            .w(relative(0.66))
            .px(px(6.))
            .disabled(self.project.busy())
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .child(self.device_name().to_owned()),
            )
            .child(div().ml(px(4.)).child("…"))
            .on_click(move |_, window, cx| Menus::set(&menus, Some(Menu::Device), window, cx));
        let group = form
            .group()
            .gap(px(form.gap))
            .child(field("Device", shortcut));
        let (inputs, outputs, status) = match setup.devices {
            Devices::Fake(_) => (
                Setup::INPUTS.len() as u16,
                Setup::OUTPUTS.len() as u16,
                None,
            ),
            Devices::Hardware(d) => {
                let Some(host) = self.hardware_host(d) else {
                    return group.child("Select an audio host in Audio setup.");
                };
                let input = d.input.map(|i| &host.devices[i]);
                let output = d.output.map(|i| &host.devices[i]);
                let rate = setup.rate_hz();
                let status = match (input, output) {
                    (Some(input), Some(output)) => {
                        let channels = RequiredChannels {
                            highest_input: setup.input,
                            highest_output: setup.output,
                        };
                        match host.route(&input.id, &output.id, rate, channels) {
                            Ok(route) => div()
                                .debug_selector(|| "route-compatible".into())
                                .text_color(rgb(THEME.colors.signal))
                                .child(if route.check_physical_routing {
                                    "Formats compatible · Check physical routing"
                                } else {
                                    "Compatible"
                                }),
                            Err(error) => div()
                                .debug_selector(|| "route-unavailable".into())
                                .text_color(rgb(THEME.colors.accent))
                                .child(error.to_string()),
                        }
                    }
                    _ => div().child("Choose input and output in Audio setup."),
                };
                (
                    input.map_or(0, |d| channel_count(&d.input, rate)),
                    output.map_or(0, |d| channel_count(&d.output, rate)),
                    Some(status),
                )
            }
        };
        let group = group
            .child(self.channel_field(
                tile,
                ("input", "Input channel"),
                inputs,
                setup.input,
                |s, i| s.input = i,
                cx,
            ))
            .child(self.channel_field(
                tile,
                ("output", "Output channel"),
                outputs,
                setup.output,
                |s, i| s.output = i,
                cx,
            ));
        group.when_some(status, |g, status| {
            g.child(status.whitespace_normal().mt(px(form.gap)))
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
            move |setup, index| {
                if index < usize::from(count) {
                    choose(setup, index as u16);
                }
            },
            cx,
        )
    }
}
