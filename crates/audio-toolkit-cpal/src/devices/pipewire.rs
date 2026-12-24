use super::{Device, DeviceDirection, InterfaceType, RouteError};

/// Candidate hardware reported by a PipeWire node. This does not establish
/// the active profile, graph links or hardware clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PipeWireNode {
    card: u32,
    device: u32,
    role: Role,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    Source,
    Sink,
}

impl PipeWireNode {
    pub fn new(direction: DeviceDirection, factory: &str, address: &str) -> Option<Self> {
        // CPAL reports Audio/Sink as duplex. Its input monitors playback.
        let role = match (direction, factory) {
            (DeviceDirection::Input, "api.alsa.pcm.source") => Role::Source,
            (DeviceDirection::Duplex, "api.alsa.pcm.sink") => Role::Sink,
            _ => return None,
        };
        let (card, device) = address.strip_prefix("hw:")?.split_once(',')?;
        let index = |s: &str| {
            let value = s.parse::<u32>().ok()?;
            (value.to_string() == s).then_some(value)
        };
        Some(Self {
            card: index(card)?,
            device: index(device)?,
            role,
        })
    }

    pub(super) fn identify(
        id: &cpal::DeviceId,
        description: &cpal::DeviceDescription,
    ) -> Option<Self> {
        if id.host().name() != "PipeWire" {
            return None;
        }
        Self::new(
            description.direction(),
            description.driver()?,
            description.address()?,
        )
    }

    pub(super) fn card(self) -> String {
        self.card.to_string()
    }

    pub(super) fn allows(self, role: Role) -> bool {
        self.role == role
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Pair {
    nodes: [PipeWireNode; 2],
    interfaces: [InterfaceType; 2],
}

pub(super) fn pair(input: &Device, output: &Device) -> Result<Pair, RouteError> {
    let candidate = |device: &Device, role| {
        device
            .pipewire
            .filter(|node| {
                node.allows(role)
                    && !matches!(
                        device.interface,
                        InterfaceType::Virtual | InterfaceType::Aggregate
                    )
                    && !matches!(
                        device.id.as_str(),
                        "unknown" | "input_default" | "output_default" | "sink_default"
                    )
                    && !device.id.ends_with(".monitor")
            })
            .ok_or(RouteError::UnverifiedPipeWire)
    };
    let source = candidate(input, Role::Source)?;
    let sink = candidate(output, Role::Sink)?;
    let interfaces = [input.interface, output.interface];
    if source.card != sink.card
        || (!interfaces.contains(&InterfaceType::Unknown) && input.interface != output.interface)
    {
        return Err(RouteError::DifferentInterfaces);
    }
    // A sandboxed client may have no local ALSA metadata. When it is
    // available, pin the same card registration as the direct ALSA host.
    if input.alsa != output.alsa {
        return Err(RouteError::UnverifiedAlsa);
    }
    Ok(Pair {
        nodes: [source, sink],
        interfaces,
    })
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use crate::devices::{discovery::reported_rate_layouts, Host};
    use audio_toolkit_measurement::RequiredChannels;
    use cpal::{
        DeviceDescriptionBuilder, DeviceId, HostId, SampleFormat, SupportedBufferSize,
        SupportedStreamConfigRange,
    };

    #[test]
    fn native_descriptions_exclude_sink_monitors_and_conflicting_graph_rates() {
        let device = |name, direction, factory, rate| {
            let description = DeviceDescriptionBuilder::new("USB")
                .direction(direction)
                .driver(factory)
                .address("hw:2,0")
                .build();
            let allowed = [44_100, 48_000].into_iter().map(|hz| {
                SupportedStreamConfigRange::new(
                    4,
                    hz,
                    hz,
                    SupportedBufferSize::Range { min: 32, max: 512 },
                    SampleFormat::F32,
                )
            });
            let layouts = reported_rate_layouts(rate, allowed);
            Device::from_description(
                &DeviceId::new(HostId::PipeWire, name),
                &description,
                Ok(layouts.clone()),
                Ok(layouts),
            )
        };
        let source = device(
            "source",
            DeviceDirection::Input,
            "api.alsa.pcm.source",
            48_000,
        );
        let sink = device("sink", DeviceDirection::Duplex, "api.alsa.pcm.sink", 48_000);
        let mut host = Host::new("PipeWire", vec![source, sink]);
        let channels = RequiredChannels {
            highest_input: 1,
            highest_output: 2,
        };

        assert!(host.devices[1].input.as_ref().unwrap().is_empty());
        assert!(host.route("source", "sink", 48_000, channels).is_ok());
        assert_eq!(
            host.route("source", "sink", 44_100, channels),
            Err(RouteError::PipeWireRate("Input", 44_100))
        );

        host.devices[1] = device("sink", DeviceDirection::Duplex, "api.alsa.pcm.sink", 44_100);
        assert_eq!(
            host.route("source", "sink", 48_000, channels),
            Err(RouteError::PipeWireRate("Output", 48_000))
        );
    }
}
