use std::path::Path;

use super::{alsa, Device, DeviceDirection, InterfaceType, RouteError};

/// Candidate hardware reported by a PipeWire node. This does not establish
/// the active profile, graph links or hardware clock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PipeWireNode {
    pub(super) card_index: u32,
    pub(super) card_id: String,
    device: Option<u32>,
    role: Role,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    Source,
    Sink,
}

impl PipeWireNode {
    pub fn new(direction: DeviceDirection, factory: &str, address: &str) -> Option<Self> {
        Self::from_address(direction, factory, address, Path::new(alsa::CARDS))
    }

    fn from_address(
        direction: DeviceDirection,
        factory: &str,
        address: &str,
        cards: &Path,
    ) -> Option<Self> {
        // CPAL reports Audio/Sink as duplex. Its input monitors playback.
        let role = match (direction, factory) {
            (DeviceDirection::Input, "api.alsa.pcm.source") => Role::Source,
            (DeviceDirection::Duplex, "api.alsa.pcm.sink") => Role::Sink,
            _ => return None,
        };
        let path = address.strip_prefix("hw:")?;
        let index = |s: &str| {
            let value = s.parse::<u32>().ok()?;
            (value.to_string() == s).then_some(value)
        };
        // An omitted PCM uses ALSA's configurable default. Keep that
        // distinct from explicit device zero when rechecking the route.
        let (card, device) = match path.split_once(',') {
            Some((card, device)) => (card, Some(index(device)?)),
            None => (path, None),
        };
        let card_index = if card.bytes().all(|b| b.is_ascii_digit()) {
            index(card)?
        } else {
            alsa::named_index(cards, card)?
        };
        Some(Self {
            card_index,
            card_id: card.to_owned(),
            device,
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

    pub(super) fn allows(&self, role: Role) -> bool {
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
            .as_ref()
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
            .cloned()
            .ok_or(RouteError::UnverifiedPipeWire)
    };
    let source = candidate(input, Role::Source)?;
    let sink = candidate(output, Role::Sink)?;
    let interfaces = [input.interface, output.interface];
    if source.card_index != sink.card_index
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

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_named_sink_pairs_with_the_numeric_source_only_while_the_card_id_matches() {
        use crate::devices::Host;
        use audio_toolkit_measurement::RequiredChannels;
        use cpal::{SampleFormat, SupportedBufferSize, SupportedStreamConfigRange};
        use std::{fs, os::unix::fs::symlink};

        let dir = tempfile::tempdir().unwrap();
        let cards = dir.path();
        fs::create_dir(cards.join("card2")).unwrap();
        fs::create_dir(cards.join("card3")).unwrap();
        symlink("card2", cards.join("Studio_1")).unwrap();
        let sink = |address| {
            PipeWireNode::from_address(DeviceDirection::Duplex, "api.alsa.pcm.sink", address, cards)
        };
        let source = PipeWireNode::new(DeviceDirection::Input, "api.alsa.pcm.source", "hw:2,1");
        let stereo = SupportedStreamConfigRange::new(
            2,
            48_000,
            48_000,
            SupportedBufferSize::Range { min: 32, max: 512 },
            SampleFormat::F32,
        );
        let device = |name: &str, pipewire, input, output| Device {
            id: name.into(),
            name: name.into(),
            pipewire,
            interface: InterfaceType::Unknown,
            wasapi: None,
            alsa: None,
            input: Ok(input),
            output: Ok(output),
        };
        let mic = device("mic", source, vec![stereo], vec![]);
        let speaker = device("speaker", sink("hw:Studio_1"), vec![], vec![stereo]);
        let mut host = Host::new("PipeWire", vec![mic, speaker]);
        let route = |host: &Host| {
            host.route(
                "mic",
                "speaker",
                48_000,
                RequiredChannels {
                    highest_input: 0,
                    highest_output: 0,
                },
            )
        };

        let selected = route(&host).unwrap();
        host.devices[1].pipewire = sink("hw:Studio_1,1");
        assert_ne!(route(&host).unwrap(), selected);
        host.devices[1].pipewire = sink("hw:2");
        assert_ne!(route(&host).unwrap(), selected);

        fs::remove_file(cards.join("Studio_1")).unwrap();
        assert!(sink("hw:Studio_1").is_none());
        symlink("card3", cards.join("Studio_1")).unwrap();
        host.devices[1].pipewire = sink("hw:Studio_1");
        assert_eq!(route(&host), Err(RouteError::DifferentInterfaces));

        for invalid in [
            "hw:card2",
            "hw:../Studio_1",
            "hw:Studio_1,",
            "hw:Studio_1,0,1",
        ] {
            assert!(sink(invalid).is_none(), "{invalid}");
        }
    }
}

#[cfg(all(test, target_os = "linux"))]
mod linux_tests {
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
                .address("hw:2")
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
