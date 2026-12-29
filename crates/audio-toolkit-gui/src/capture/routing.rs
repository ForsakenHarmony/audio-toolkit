use super::{Devices, Hardware, Setup};
use audio_toolkit_cpal::devices::Host;
use audio_toolkit_project::{AudioRouting, RoutedChannel};

impl Setup {
    pub fn rate_index(rate_hz: u32) -> Option<usize> {
        Self::RATES.iter().position(|&(_, hz)| hz == rate_hz)
    }

    pub fn routing(self, hosts: &[Host]) -> Option<AudioRouting> {
        let endpoint = |device_id: &str, device_name: &str, channel| RoutedChannel {
            device_id: device_id.into(),
            device_name: device_name.into(),
            channel,
        };
        let (host, input, output) = match self.devices {
            Devices::Fake(index) => {
                if usize::from(self.input) >= Self::INPUTS.len()
                    || usize::from(self.output) >= Self::OUTPUTS.len()
                {
                    return None;
                }
                let name = Self::DEVICES.get(index)?.0;
                (
                    Self::FAKE_HOST.into(),
                    Some(endpoint(name, name, self.input)),
                    Some(endpoint(name, name, self.output)),
                )
            }
            Devices::Hardware(devices) => {
                let host = hosts.get(devices.host)?;
                let channel = |index: Option<usize>, channel| {
                    let device = host.devices.get(index?)?;
                    Some(endpoint(&device.id, &device.name, channel))
                };
                (
                    host.name.clone(),
                    channel(devices.input, self.input),
                    channel(devices.output, self.output),
                )
            }
        };
        Some(AudioRouting {
            host,
            rate_hz: self.rate_hz,
            input,
            output,
        })
    }

    pub fn matched(saved: &AudioRouting, hosts: &[Host]) -> Option<Self> {
        Self::rate_index(saved.rate_hz)?;
        Self::match_devices(saved, hosts)
    }

    pub fn suggested_devices(saved: &AudioRouting, hosts: &[Host]) -> Devices {
        if let Some(setup) = Self::match_devices(saved, hosts) {
            return setup.devices;
        }
        if saved.host == Self::FAKE_HOST {
            return Devices::default();
        }
        Devices::Hardware(Hardware {
            host: unique_host(&saved.host, hosts).unwrap_or(hosts.len()),
            ..Hardware::default()
        })
    }

    // Fake devices have no hardware clock. They can still be identified for
    // display when the saved rate is outside the capture menu.
    fn match_devices(saved: &AudioRouting, hosts: &[Host]) -> Option<Self> {
        let input = saved.input.as_ref()?;
        let output = saved.output.as_ref()?;
        let devices = match saved.host.as_str() {
            Self::FAKE_HOST => Devices::Fake(
                Self::DEVICES
                    .iter()
                    .position(|&(name, _)| name == input.device_id)?,
            ),
            "CoreAudio" => {
                let host = unique_host(&saved.host, hosts)?;
                let find = |channel: &RoutedChannel| {
                    hosts[host]
                        .devices
                        .iter()
                        .position(|d| d.id == channel.device_id)
                };
                let input = find(input)?;
                let output = find(output)?;
                Devices::Hardware(Hardware {
                    host,
                    input: Some(input),
                    output: Some(output),
                    separate: input != output,
                })
            }
            // ALSA card numbers, PipeWire names and WASAPI endpoints can outlive
            // the connection they described. Require a fresh choice on those hosts.
            _ => return None,
        };
        let setup = Self {
            devices,
            input: input.channel,
            output: output.channel,
            rate_hz: saved.rate_hz,
            ..Self::default()
        };
        if matches!(devices, Devices::Hardware(_)) {
            setup.route(hosts).ok()?;
        }
        (setup.routing(hosts)? == *saved).then_some(setup)
    }
}

pub fn unique_host(name: &str, hosts: &[Host]) -> Option<usize> {
    let mut matches = hosts.iter().enumerate().filter(|(_, h)| h.name == name);
    let (index, _) = matches.next()?;
    matches.next().is_none().then_some(index)
}
