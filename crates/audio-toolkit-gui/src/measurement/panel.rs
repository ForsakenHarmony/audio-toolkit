use std::time::Duration;

use super::MeasurementWorkspace;
use crate::capture::Setup;
use audio_toolkit_measurement::Sweep;
use audio_toolkit_tiling::{DropdownHost, TileId};
use audio_toolkit_ui::{
    caption_row, field, form_body, shortcut_button, slider_field, Dropdown, Form, Linear, Slider,
};
use gpui::{prelude::*, px, Context, Div, Window};

// Dropdown uses static labels. Keep them alongside the values supplied to capture.
const fn labels<T: Copy, const N: usize>(choices: [(&'static str, T); N]) -> [&'static str; N] {
    let mut labels = [""; N];
    let mut i = 0;
    while i < N {
        labels[i] = choices[i].0;
        i += 1;
    }
    labels
}

impl MeasurementWorkspace {
    pub(super) fn set_level(&mut self, value: f32) {
        self.project.setup.sweep.peak_dbfs = value;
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
            return field(label, menu.value());
        }
        field(
            label,
            self.dropdown(
                tile,
                menu,
                menu.field_trigger(if label == "Device" { 0.64 } else { 0.50 }),
                cx,
                move |this, index, _| choose(&mut this.project.setup, index),
            ),
        )
    }

    fn duration(
        &self,
        tile: TileId,
        (id, label): (&'static str, &'static str),
        choices: &'static [(&str, u64)],
        labels: &'static [&'static str],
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
            Dropdown::new(id, label, labels, index),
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
        let form = Form::new(window.viewport_size().height <= px(690.));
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

        let routing = form
            .group()
            .gap(px(form.gap))
            .child(self.choice(
                tile,
                "Device",
                Dropdown::new(
                    "device",
                    "Audio device",
                    &const { labels(Setup::DEVICES) },
                    setup.device,
                ),
                |s, i| s.device = i,
                cx,
            ))
            .child(self.choice(
                tile,
                "Input",
                Dropdown::new("input", "Input channel", Setup::INPUTS, setup.input),
                |s, i| s.input = i,
                cx,
            ))
            .child(self.choice(
                tile,
                "Output",
                Dropdown::new("output", "Output channel", Setup::OUTPUTS, setup.output),
                |s, i| s.output = i,
                cx,
            ))
            .child(self.choice(
                tile,
                "Project rate",
                Dropdown::new(
                    "rate",
                    "Project sample rate",
                    &const { labels(Setup::RATES) },
                    setup.rate,
                ),
                |s, i| s.rate = i,
                cx,
            ));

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
                &const { labels(LEAD) },
                |s| &mut s.sweep.lead_in,
                cx,
            ))
            .child(self.duration(
                tile,
                ("tail", "Tail"),
                &TAIL,
                &const { labels(TAIL) },
                |s| &mut s.sweep.tail,
                cx,
            ))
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

        let can_stop = self.project.can_stop();
        let action = if can_stop {
            shortcut_button("stop-sweep", "Stop sweep", "Esc").aria_keyshortcuts("Escape")
        } else {
            shortcut_button("capture-sweep", "Capture sweep", "C").disabled(self.project.busy())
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
            .overflow_y_scroll()
            .child(routing)
            .child(form.heading("Stimulus"))
            .child(stimulus)
            .child(action.mt(px(form.gap * 2.)))
            .child(
                caption_row()
                    .mt(px(form.gap))
                    .child(format!("Delay · {} ms", Setup::DELAY_MS))
                    .child("No hardware"),
            )
    }
}
