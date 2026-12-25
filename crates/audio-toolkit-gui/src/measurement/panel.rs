mod routing;

use std::time::Duration;

use super::MeasurementWorkspace;
use crate::capture::{Devices, Setup};
use audio_toolkit_measurement::Sweep;
use audio_toolkit_theme::ui;
use audio_toolkit_tiling::{DropdownHost, TileId};
use audio_toolkit_ui::{
    action_button, caption_row, field, scrollable_form, shortcut_button, slider_field, Dropdown,
    Form, Linear, Slider,
};
use gpui::{prelude::*, Context, Div, Window};

impl MeasurementWorkspace {
    pub(super) fn set_level(&mut self, value: f32) {
        self.project
            .edit_setup(|setup| setup.sweep.peak_dbfs = value);
    }

    fn choice(
        &self,
        tile: TileId,
        label: &'static str,
        menu: Dropdown,
        minimum_width: f32,
        choose: impl Fn(&mut Setup, usize) + Copy + 'static,
        cx: &mut Context<Self>,
    ) -> Div {
        if self.project.busy() {
            return field(label, menu.value().to_owned());
        }
        field(
            label,
            self.dropdown(
                tile,
                menu,
                menu.field_trigger(0.50).min_w(ui(minimum_width)),
                cx,
                move |this, index, _| this.project.edit_setup(|setup| choose(setup, index)),
            ),
        )
    }

    fn duration<const N: usize>(
        &self,
        tile: TileId,
        (id, label): (&'static str, &'static str),
        choices: &'static [(&str, u64); N],
        value: fn(&mut Setup) -> &mut Duration,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut setup = self.project.setup();
        let current = *value(&mut setup);
        let index = choices
            .iter()
            .position(|&(_, ms)| Duration::from_millis(ms) == current)
            .unwrap();
        self.choice(
            tile,
            label,
            Dropdown::new(id, label, &choices.map(|(name, _)| name), index),
            74.,
            move |s, i| *value(s) = Duration::from_millis(choices[i].1),
            cx,
        )
    }

    pub(super) fn panel(
        &self,
        tile: TileId,
        width: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let form = Form::for_window(window);
        let narrow = width < 196.;
        let setup = self.project.setup();
        let sweep = setup.sweep;
        let level = format!("{:.0} dBFS", sweep.peak_dbfs);
        const LEAD: [(&str, u64); 3] = [("50 ms", 50), ("100 ms", 100), ("250 ms", 250)];
        const TAIL: [(&str, u64); 4] = [
            ("5 ms", 5),
            ("100 ms", 100),
            ("500 ms", 500),
            ("1,000 ms", 1000),
        ];

        let routing = self.capture_routing(tile, &form, narrow, cx);
        let fake = matches!(setup.devices, Devices::Fake(_));

        let pipewire = matches!(setup.devices, Devices::Hardware(d) if self.hardware_host(d).is_some_and(|h| h.name == "PipeWire"));
        let signal = setup.stimulus();
        let frequency = format!(
            "{} Hz – {}",
            Sweep::START_HZ,
            audio_toolkit_plots::format_hz(signal.end_hz() as f32)
        );
        let stimulus = form
            .group()
            .gap(ui(form.gap))
            .child(field(
                if narrow {
                    "Log sweep"
                } else {
                    "Logarithmic sweep"
                },
                format!("{} s", Sweep::SECONDS),
            ))
            .child(if narrow {
                caption_row().child(frequency)
            } else {
                field("Frequency", frequency)
            })
            .child(self.duration(
                tile,
                ("lead", if narrow { "Lead" } else { "Lead-in" }),
                &LEAD,
                |s| &mut s.sweep.lead_in,
                cx,
            ))
            .child(self.duration(tile, ("tail", "Tail"), &TAIL, |s| &mut s.sweep.tail, cx))
            .child(if self.project.busy() {
                field(if narrow { "Peak" } else { "Playback peak" }, level)
            } else {
                let slider = Slider::new(
                    "peak",
                    "Playback peak",
                    sweep.peak_dbfs,
                    Linear::new(-60., -6.),
                    1.,
                )
                .render(cx, |this, drag| this.drag = Some(drag), Self::set_level);
                if narrow {
                    audio_toolkit_ui::stacked_slider_field("Peak", slider, level)
                } else {
                    slider_field("Playback peak", slider, level)
                }
            });

        let hardware_ready = !self.audio.scanning_hardware(setup)
            && self.project.hardware_route(&self.audio.hosts).is_some();
        let can_stop = self.project.can_stop();
        let action = if can_stop {
            shortcut_button("stop-sweep", "Stop sweep", "Esc").aria_keyshortcuts("Escape")
        } else if fake {
            shortcut_button("capture-sweep", "Capture sweep", "C").disabled(self.project.busy())
        } else {
            action_button("capture-sweep", "Capture sweep")
                .disabled(self.project.busy() || !hardware_ready)
        }
        .on_click(cx.listener(move |this, click: &gpui::ClickEvent, _, cx| {
            // The first click swaps the action under the pointer.
            if click.click_count() > 1 {
                return;
            }
            if can_stop {
                this.stop_sweep(cx);
            } else {
                this.capture(cx);
            }
        }));

        scrollable_form("capture-fields")
            .child(routing)
            .child(form.heading("Stimulus"))
            .child(stimulus)
            .child(self.meters.clone())
            .when(self.project.folders().len() > 1, |body| {
                let folders = self.project.folders();
                let options: Vec<_> = folders.iter().map(|f| f.name.as_str()).collect();
                let index = folders
                    .iter()
                    .position(|f| f.id == self.project.destination())
                    .unwrap();
                let menu = Dropdown::new("capture-folder", "Save to", &options, index);
                body.child(if self.project.busy() {
                    field("Save to", menu.value().to_owned())
                } else {
                    field(
                        "Save to",
                        self.dropdown(tile, menu, menu.field_trigger(0.55), cx, |this, i, _| {
                            this.project.set_destination(this.project.folders()[i].id);
                        }),
                    )
                })
            })
            .child(action.mt(ui(form.gap * 2.)))
            .when(fake, |body| {
                body.child(
                    caption_row()
                        .mt(ui(form.gap))
                        .child(format!("Delay · {} ms", Setup::DELAY_MS))
                        .child("Fake audio"),
                )
            })
            .when(pipewire, |body| {
                body.child(caption_row().mt(ui(form.gap)).child(if hardware_ready {
                    "Experimental · PipeWire"
                } else {
                    "Confirm in Audio setup"
                }))
            })
    }
}
