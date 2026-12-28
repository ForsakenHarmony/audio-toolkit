use super::{Devices, Hardware, Host, MeasurementWorkspace, Restore, Setup};
use crate::audio_defaults::AudioDefaults;
use gpui::Context;

impl MeasurementWorkspace {
    pub(in crate::measurement) fn initialize_routing(&mut self, cx: &mut Context<Self>) {
        self.audio.restore = if self.project.routing().is_some() {
            Restore::Suggest
        } else if let Some(saved) = cx.default_global::<AudioDefaults>().routing.clone() {
            self.project.set_routing(saved);
            Restore::MatchDefault
        } else {
            self.project
                .set_routing(self.project.setup().routing(&[]).unwrap());
            return;
        };
        let saved = self.project.routing().unwrap();
        let fake = saved.host == "Fake audio";
        let rate_hz = saved.rate_hz;
        self.project.edit_setup(|setup| {
            setup.rate_hz = rate_hz;
            if !fake {
                setup.select_devices(Devices::Hardware(Hardware::default()));
            }
        });
        if fake {
            self.match_routing();
        } else {
            self.ensure_discovered(cx);
        }
    }

    pub(super) fn match_routing(&mut self) {
        if !matches!(self.audio.restore, Restore::MatchDefault | Restore::Suggest) {
            return;
        }
        let saved = self.project.routing().unwrap();
        let hosts = &self.audio.hosts;
        let matched = Setup::matched(saved, hosts);
        let mut next = self.project.setup();
        if let Some(setup) = matched {
            next = Setup {
                sweep: next.sweep,
                ..setup
            };
        } else {
            let host = crate::capture::unique_host(&saved.host, hosts).unwrap_or(hosts.len());
            next.select_devices(Devices::Hardware(Hardware {
                host,
                ..Hardware::default()
            }));
        }
        self.project.edit_setup(|setup| *setup = next);
        self.audio.restore = if matched.is_some() && self.audio.restore == Restore::MatchDefault {
            Restore::Active
        } else {
            Restore::Suggest
        };
    }

    pub(in crate::measurement) fn edit_audio_setup(
        &mut self,
        cx: &mut Context<Self>,
        edit: impl FnOnce(&mut Setup, &[Host]),
    ) {
        let before = self.project.setup();
        self.project
            .edit_setup(|setup| edit(setup, &self.audio.hosts));
        let setup = self.project.setup();
        let endpoints_changed = (before.devices, before.input, before.output)
            != (setup.devices, setup.input, setup.output);
        if !endpoints_changed && before.rate_hz == setup.rate_hz {
            return;
        }
        if matches!(self.audio.restore, Restore::MatchDefault | Restore::Suggest) {
            self.audio.restore = Restore::Choosing {
                saved_rate_hz: self.project.routing().unwrap().rate_hz,
                chose_device: false,
            };
        }
        if let Restore::Choosing { chose_device, .. } = &mut self.audio.restore {
            *chose_device |= before.devices != setup.devices;
        }
        if before.rate_hz != setup.rate_hz {
            self.project.set_project_rate(setup.rate_hz);
        }
        if self.audio.routing_pending() {
            return;
        }
        if let Devices::Hardware(devices) = setup.devices {
            // A rescan clears the pickers. A rate edit must leave the saved endpoints intact.
            if !endpoints_changed && (devices.input.is_none() || devices.output.is_none()) {
                return;
            }
            // The host picker clears both endpoints. Ignore other changes to
            // the old device list while its replacement is pending.
            if self.audio.pending.is_some()
                && matches!(before.devices, Devices::Hardware(old) if old.host == devices.host)
            {
                return;
            }
        }
        self.remember_route(cx);
    }

    pub(super) fn remember_route(&mut self, cx: &mut Context<Self>) {
        let setup = self.project.setup();
        let Some(route) = setup.routing(&self.audio.hosts) else {
            return;
        };
        self.project.set_routing(route.clone());
        if setup.supported_rate()
            && (matches!(setup.devices, Devices::Fake(_))
                || (self.audio.pending.is_none()
                    && self.project.hardware_route(&self.audio.hosts).is_some()))
        {
            cx.default_global::<AudioDefaults>().remember(route);
        }
    }
}
