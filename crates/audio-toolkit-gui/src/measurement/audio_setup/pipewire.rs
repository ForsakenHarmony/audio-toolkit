use audio_toolkit_theme::{ui, THEME};
use audio_toolkit_ui::{field, switch, Form};
use gpui::{div, prelude::*, rgb, Context, Div};

use super::{Hardware, MeasurementWorkspace, Setup};

impl MeasurementWorkspace {
    pub(super) fn pipewire_consent(
        &self,
        devices: Hardware,
        form: &Form,
        cx: &Context<Self>,
    ) -> Div {
        let setup = self.project.setup();
        let group = form.group().gap(ui(form.gap)).whitespace_normal()
            .child(div().text_color(rgb(THEME.plot.reference)).child("Unverified PipeWire route"))
            .child("PipeWire can resample, mix or reroute audio during a sweep. Check that only the intended output plays and the input is a physical return.");
        if devices.input.is_none() || devices.output.is_none() {
            return group.child("Choose a physical input and output on one interface. Try its Pro Audio profile, then rescan.");
        }
        let route = match setup.route(&self.audio.hosts) {
            Ok(route) => route,
            Err(error) => return group.child(Self::route_warning(error, "setup-route-error")),
        };
        if self.audio.routing_pending() {
            return group;
        }
        let group = group
            .child(format!(
                "Use Pro Audio. Set graph and interface to {}.",
                Setup::rate_label(setup.rate_hz)
            ))
            .child(
                div()
                    .debug_selector(|| "pipewire-channels".into())
                    .child(format!(
                        "Out {} → In {} · {:.0} dBFS",
                        setup.output + 1,
                        setup.input + 1,
                        setup.sweep.peak_dbfs
                    )),
            );
        if self.project.busy() || self.audio.pending.is_some() {
            return group;
        }
        let confirmed = self.project.pipewire_confirmed(&route);
        let toggle = cx.listener(move |this, _, _, cx| {
            if !this.project.busy() && this.audio.pending.is_none() && this.project.setup() == setup
            {
                this.project
                    .confirm_pipewire((!confirmed).then(|| route.clone()));
                if !confirmed {
                    this.remember_route(cx);
                }
                cx.notify();
            }
        });
        let label = "I checked the ports and sample rate";
        group.child(field(
            label,
            switch("confirm-pipewire", label, confirmed)
                .on_change(move |_, event, window, cx| toggle(event, window, cx)),
        ))
    }
}
