mod routing;

use std::time::Duration;

use super::MeasurementWorkspace;
use crate::capture::{Devices, Setup};
use audio_toolkit_measurement::Sweep;
use audio_toolkit_tiling::{DropdownHost, TileId};
use audio_toolkit_ui::{
    action_button, caption_row, field, form_body, shortcut_button, slider_field, Dropdown, Form,
    Linear, Slider,
};
use gpui::{prelude::*, px, Context, Div, Window};

impl MeasurementWorkspace {
    pub(super) fn set_level(&mut self, value: f32) {
        self.project.setup.sweep.peak_dbfs = value;
        self.project.invalidate_changed_route();
    }

    fn choice(
        &self,
        tile: TileId,
        label: &'static str,
        menu: Dropdown,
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
                menu.field_trigger(0.50),
                cx,
                move |this, index, _| {
                    choose(&mut this.project.setup, index);
                    this.project.invalidate_changed_route();
                },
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
        let mut setup = self.project.setup;
        let current = *value(&mut setup);
        let index = choices
            .iter()
            .position(|&(_, ms)| Duration::from_millis(ms) == current)
            .unwrap();
        self.choice(
            tile,
            label,
            Dropdown::new(id, label, &choices.map(|(name, _)| name), index),
            move |s, i| *value(s) = Duration::from_millis(choices[i].1),
            cx,
        )
    }

    pub(super) fn panel(
        &self,
        tile: TileId,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let form = Form::for_window(window);
        let setup = self.project.setup;
        let sweep = setup.sweep;
        let level = format!("{:.0} dBFS", sweep.peak_dbfs);
        const LEAD: [(&str, u64); 3] = [("50 ms", 50), ("100 ms", 100), ("250 ms", 250)];
        const TAIL: [(&str, u64); 4] = [
            ("5 ms", 5),
            ("100 ms", 100),
            ("500 ms", 500),
            ("1,000 ms", 1000),
        ];

        let routing = self.capture_routing(tile, &form, cx);
        let fake = matches!(setup.devices, Devices::Fake(_));

        let pipewire = matches!(setup.devices, Devices::Hardware(d) if self.hardware_host(d).is_some_and(|h| h.name == "PipeWire"));
        let signal = setup.stimulus();
        let stimulus = form
            .group()
            .gap(px(form.gap))
            .child(field("Logarithmic sweep", format!("{} s", Sweep::SECONDS)))
            .child(field(
                "Frequency",
                format!(
                    "{} Hz – {}",
                    Sweep::START_HZ,
                    audio_toolkit_plots::format_hz(signal.end_hz() as f32)
                ),
            ))
            .child(self.duration(
                tile,
                ("lead", "Lead-in"),
                &LEAD,
                |s| &mut s.sweep.lead_in,
                cx,
            ))
            .child(self.duration(tile, ("tail", "Tail"), &TAIL, |s| &mut s.sweep.tail, cx))
            .child(if self.project.busy() {
                field("Playback peak", level)
            } else {
                slider_field(
                    "Playback peak",
                    Slider::new(
                        "peak",
                        "Playback peak",
                        sweep.peak_dbfs,
                        Linear::new(-60., -6.),
                        1.,
                    )
                    .render(
                        cx,
                        |this, drag| this.drag = Some(drag),
                        Self::set_level,
                    ),
                    level,
                )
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

        form_body()
            .id("capture-fields")
            .child(routing)
            .child(form.heading("Stimulus"))
            .child(stimulus)
            .child(self.meters.clone())
            .child(action.mt(px(form.gap * 2.)))
            .when(fake, |body| {
                body.child(
                    caption_row()
                        .mt(px(form.gap))
                        .child(format!("Delay · {} ms", Setup::DELAY_MS))
                        .child("Fake audio"),
                )
            })
            .when(pipewire, |body| {
                body.child(caption_row().mt(px(form.gap)).child(if hardware_ready {
                    "Experimental · PipeWire"
                } else {
                    "Confirm in Audio setup"
                }))
            })
            .map(audio_toolkit_ui::scrollable)
    }
}
