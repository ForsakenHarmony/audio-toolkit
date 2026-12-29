use super::{Devices, Discovery, Hardware, MeasurementWorkspace, Restore, Setup};
use crate::audio_defaults::AudioDefaults;
use gpui::Context;

impl MeasurementWorkspace {
    pub(in crate::measurement) fn initialize_routing(&mut self, cx: &mut Context<Self>) {
        self.audio.restore = if let Some(saved) = self.project.routing() {
            Restore::Suggest {
                saved_rate_hz: saved.rate_hz,
                chose_device: false,
            }
        } else if let Some(saved) = cx.default_global::<AudioDefaults>().routing.clone() {
            let saved_rate_hz = saved.rate_hz;
            self.project.set_routing(saved);
            Restore::MatchDefault { saved_rate_hz }
        } else {
            self.project
                .set_routing(self.project.setup().routing(&[]).unwrap());
            return;
        };
        let saved = self.project.routing().unwrap();
        let fake = saved.host == Setup::FAKE_HOST;
        let rate_hz = saved.rate_hz;
        self.project.edit_setup(|setup| {
            setup.rate_hz = rate_hz;
            if !fake {
                setup.select_devices(Devices::Hardware(Hardware::default()));
            }
        });
        if fake {
            self.match_routing(cx);
        } else {
            self.ensure_discovered(cx);
        }
    }

    pub(super) fn match_routing(&mut self, cx: &mut Context<Self>) {
        let (saved_rate_hz, is_default) = match self.audio.restore {
            Restore::MatchDefault { saved_rate_hz } => (saved_rate_hz, true),
            Restore::Suggest {
                saved_rate_hz,
                chose_device: false,
            } => (saved_rate_hz, false),
            _ => return,
        };
        let mut saved = self.project.routing().unwrap().clone();
        let hosts = &self.audio.hosts;
        if is_default {
            // A new project's rate can change while we wait for the first scan.
            if let Some(setup) = Setup::matched(&saved, hosts) {
                self.project.edit_setup(|current| {
                    *current = Setup {
                        sweep: current.sweep,
                        ..setup
                    };
                });
                self.audio.restore = Restore::Active;
                if saved.rate_hz != saved_rate_hz {
                    self.remember_route(cx);
                }
                return;
            }
        }

        // Match the original suggestion without reverting a rate edit.
        saved.rate_hz = saved_rate_hz;
        let devices = Setup::suggested_devices(&saved, hosts);
        self.project
            .edit_setup(|setup| setup.select_devices(devices));
        self.audio.restore = Restore::Suggest {
            saved_rate_hz,
            chose_device: false,
        };
    }

    pub(in crate::measurement) fn edit_audio_setup(
        &mut self,
        cx: &mut Context<Self>,
        edit: impl FnOnce(&mut Setup, &mut Discovery),
    ) {
        let before = self.project.setup();
        self.project
            .edit_setup(|setup| edit(setup, &mut self.audio));
        let setup = self.project.setup();
        let devices_changed = before.devices != setup.devices;
        let endpoints_changed =
            devices_changed || (before.input, before.output) != (setup.input, setup.output);
        if !endpoints_changed && before.rate_hz == setup.rate_hz {
            return;
        }
        if before.rate_hz != setup.rate_hz {
            self.project.set_project_rate(setup.rate_hz);
        }
        if let Some(saved_rate_hz) = self.audio.restore.saved_rate_hz() {
            if devices_changed {
                self.audio.restore = Restore::Suggest {
                    saved_rate_hz,
                    chose_device: true,
                };
            }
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
