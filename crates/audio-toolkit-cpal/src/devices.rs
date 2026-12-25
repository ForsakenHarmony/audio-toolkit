//! CPAL discovery and sweep routing. A snapshot contains no live devices.
//! Resolve IDs again after rescanning, even within the same process.

mod alsa;
mod discovery;
mod pipewire;
mod wasapi;
pub(crate) use alsa::card_dir;
pub use alsa::AlsaCardRegistration;
pub use discovery::discover;
pub(crate) use discovery::{host_ids, input_layouts, output_layouts};
pub use pipewire::PipeWireNode;
pub use wasapi::WasapiEndpoint;

use cpal::SupportedStreamConfig;
pub use cpal::{
    DeviceDirection, ErrorKind, InterfaceType, SampleFormat, SupportedBufferSize,
    SupportedStreamConfigRange,
};
use thiserror::Error;

use audio_toolkit_measurement::{DuplexConfig, RequiredChannels};

pub type Capabilities = Result<Vec<SupportedStreamConfigRange>, cpal::Error>;

#[derive(Debug)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub interface: InterfaceType,
    pub pipewire: Option<PipeWireNode>,
    pub wasapi: Option<WasapiEndpoint>,
    pub alsa: Option<AlsaCardRegistration>,
    pub input: Capabilities,
    pub output: Capabilities,
}

impl Device {
    /// A listed input can still be unavailable. Check the route before capture.
    pub fn has_input(&self) -> bool {
        self.listed(&self.input, pipewire::Role::Source)
    }

    /// A listed output can still be unavailable. Check the route before capture.
    pub fn has_output(&self) -> bool {
        self.listed(&self.output, pipewire::Role::Sink)
    }

    fn listed(&self, caps: &Capabilities, role: pipewire::Role) -> bool {
        match caps {
            Ok(ranges) => !ranges.is_empty(),
            // PipeWire identifies a physical node's role independently of its
            // reported formats. A busy ALSA PCM also identifies a direction,
            // but other open errors can mean the direction does not exist.
            Err(error) => match &self.pipewire {
                Some(node) => node.allows(role),
                None => self.alsa.is_some() && error.kind() == ErrorKind::DeviceBusy,
            },
        }
    }

    pub(crate) fn from_description(
        id: &cpal::DeviceId,
        description: &cpal::DeviceDescription,
        input: Capabilities,
        output: Capabilities,
    ) -> Self {
        let pipewire = PipeWireNode::identify(id, description);
        // Keep monitor channels and software nodes out of device pickers.
        let (input, output) = if id.host().name() == "PipeWire" {
            let allowed = |role| pipewire.as_ref().is_some_and(|node| node.allows(role));
            (
                if allowed(pipewire::Role::Source) {
                    input
                } else {
                    Ok(vec![])
                },
                if allowed(pipewire::Role::Sink) {
                    output
                } else {
                    Ok(vec![])
                },
            )
        } else {
            (input, output)
        };
        Self {
            id: id.id().to_owned(),
            name: description.name().to_owned(),
            interface: description.interface_type(),
            wasapi: wasapi::identify(id, description.direction()),
            alsa: if id.host().name() == "ALSA" {
                AlsaCardRegistration::identify(id.id())
            } else {
                pipewire
                    .as_ref()
                    .and_then(|node| AlsaCardRegistration::for_card(&node.card_index.to_string()))
            },
            pipewire,
            input,
            output,
        }
    }
}

#[derive(Debug)]
pub struct Host {
    pub name: String,
    pub devices: Vec<Device>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    pipewire: Option<pipewire::Pair>,
    wasapi: Option<wasapi::Interface>,
    pub(crate) alsa: Option<AlsaCardRegistration>,
    pub config: DuplexConfig,
    pub channels: RequiredChannels,
    pub input: SupportedStreamConfig,
    pub output: SupportedStreamConfig,
}

impl Route {
    pub(crate) fn same_selection(&self, current: &Self) -> bool {
        // CoreAudio's advertised buffer range can change when a sweep
        // changes the nominal rate. Compare the period we actually request.
        if self.config.host != "CoreAudio" {
            return self == current;
        }
        let layout = |s: &SupportedStreamConfig| (s.config(), s.sample_format(), period(s));
        self.config == current.config
            && self.channels == current.channels
            && layout(&self.input) == layout(&current.input)
            && layout(&self.output) == layout(&current.output)
    }
}

#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum RouteError {
    #[error("{0} device is missing or its ID is ambiguous. Choose Rescan in Audio setup.")]
    Device(&'static str),
    #[error("Choose direct ALSA hardware (hw). This PCM does not identify a physical card without conversion.")]
    Indirect,
    #[error("ALSA card IDs differ. Choose the same numeric card ID for input and output.")]
    DifferentCardIds,
    #[error("Cannot verify the ALSA card connection. Choose Rescan in Audio setup.")]
    UnverifiedAlsa,
    #[error("CPAL cannot confirm that these {0} devices share one physical interface")]
    Ambiguous(String),
    #[error("Choose a physical PipeWire input and output with direct ALSA paths. Try the Pro Audio profile.")]
    UnverifiedPipeWire,
    #[error("{0} is unavailable at {1} Hz on PipeWire. Match the graph and interface to the project rate, then rescan.")]
    PipeWireRate(&'static str, u32),
    #[error("Playback loopback cannot serve as a WASAPI microphone input")]
    Loopback,
    #[error("Windows cannot confirm a shared interface. Choose both devices on one external USB audio interface.")]
    UnverifiedWasapi,
    #[error("These devices belong to different audio interfaces. Choose both devices on the same interface.")]
    DifferentInterfaces,
    #[error("{0} channel {1} is unavailable at the project rate of {2} Hz")]
    Channel(&'static str, u32, u32),
    #[error("{0} capabilities unavailable: {1}")]
    Capabilities(&'static str, String),
    #[error("{0} does not support the project rate of {1} Hz")]
    Rate(&'static str, u32),
}

impl Host {
    pub fn new(name: &str, devices: Vec<Device>) -> Self {
        Self {
            name: name.into(),
            devices,
            warnings: Vec::new(),
        }
    }

    pub(crate) fn device(&self, id: &str, direction: &'static str) -> Result<&Device, RouteError> {
        let mut matches = self.devices.iter().filter(|d| d.id == id);
        match (matches.next(), matches.next()) {
            (Some(device), None) if !id.is_empty() => Ok(device),
            _ => Err(RouteError::Device(direction)),
        }
    }

    pub fn route(
        &self,
        input: &str,
        output: &str,
        rate_hz: u32,
        channels: RequiredChannels,
    ) -> Result<Route, RouteError> {
        let input = self.device(input, "Input")?;
        let output = self.device(output, "Output")?;

        let mut pipewire = None;
        let wasapi = match self.name.as_str() {
            "ALSA" => {
                if alsa_card(&input.id)? != alsa_card(&output.id)? {
                    return Err(RouteError::DifferentCardIds);
                }
                if input.alsa.is_none() || input.alsa != output.alsa {
                    return Err(RouteError::UnverifiedAlsa);
                }
                None
            }
            "CoreAudio" if input.id == output.id && input.interface != InterfaceType::Aggregate => {
                None
            }
            "WASAPI" => Some(wasapi::pair(input, output)?),
            "PipeWire" => {
                pipewire = Some(pipewire::pair(input, output)?);
                None
            }
            _ => return Err(RouteError::Ambiguous(self.name.clone())),
        };

        let layout = |caps: &Capabilities, direction, index| {
            select(caps, direction, rate_hz, index).map_err(|error| match error {
                RouteError::Rate(side, rate) if pipewire.is_some() => {
                    RouteError::PipeWireRate(side, rate)
                }
                other => other,
            })
        };
        let input_layout = layout(&input.input, "Input", channels.highest_input)?;
        let output_layout = layout(&output.output, "Output", channels.highest_output)?;
        // At −60 dBFS every sample truncates to silence in eight-bit PCM.
        if output_layout.sample_format().bits_per_sample() < 16 {
            return Err(RouteError::Capabilities(
                "Output",
                "sweep playback needs at least 16-bit PCM".into(),
            ));
        }

        Ok(Route {
            wasapi,
            pipewire,
            alsa: input.alsa,
            channels,
            config: DuplexConfig {
                host: self.name.clone(),
                input_device: input.id.clone(),
                output_device: output.id.clone(),
                rate_hz,
            },
            input: input_layout,
            output: output_layout,
        })
    }
}

fn pcm(range: &SupportedStreamConfigRange) -> bool {
    range.channels() > 0
        && !range.sample_format().is_dsd()
        && range.min_sample_rate() > 0
        && range.min_sample_rate() <= range.max_sample_rate()
}

pub(crate) fn period(layout: &SupportedStreamConfig) -> Option<u32> {
    let SupportedBufferSize::Range { min, max } = *layout.buffer_size() else {
        return None;
    };
    (min > 0 && min <= max && min <= 8192).then(|| 256_u32.clamp(min, max))
}

fn layouts(
    ranges: &[SupportedStreamConfigRange],
    rate: u32,
) -> impl Iterator<Item = SupportedStreamConfig> + '_ {
    ranges
        .iter()
        .filter(|r| pcm(r))
        .filter_map(move |r| r.try_with_sample_rate(rate))
}

/// Number of selectable channels at this rate, before checking the other device.
pub fn channel_count(caps: &Capabilities, rate: u32) -> u16 {
    let Ok(ranges) = caps else { return 0 };
    layouts(ranges, rate)
        .filter(|layout| period(layout).is_some())
        .map(|layout| layout.channels())
        .max()
        .unwrap_or(0)
}

fn select(
    caps: &Capabilities,
    direction: &'static str,
    rate: u32,
    index: u16,
) -> Result<SupportedStreamConfig, RouteError> {
    let ranges = caps
        .as_ref()
        .map_err(|e| RouteError::Capabilities(direction, e.to_string()))?;
    if !ranges.iter().any(pcm) {
        return Err(RouteError::Capabilities(direction, "no PCM layouts".into()));
    }
    let mut at_rate = layouts(ranges, rate).peekable();
    if at_rate.peek().is_none() {
        return Err(RouteError::Rate(direction, rate));
    }
    let mut matching = at_rate
        .filter(|layout| layout.channels() > index)
        .peekable();
    if matching.peek().is_none() {
        return Err(RouteError::Channel(direction, u32::from(index) + 1, rate));
    }
    // ALSA can enumerate 8-bit PCM first. Prefer precision for quiet sweeps,
    // then the narrowest layout that includes the requested channel.
    matching
        .filter(|layout| period(layout).is_some())
        .min_by_key(|layout| {
            use std::cmp::Reverse;
            let format = layout.sample_format();
            (
                Reverse(format.bits_per_sample().min(32)),
                Reverse(format.is_float()),
                layout.channels(),
                format.sample_size(),
            )
        })
        .ok_or_else(|| {
            RouteError::Capabilities(
                direction,
                "no known compatible buffer size up to 8192 frames for this channel and rate"
                    .into(),
            )
        })
}

// CPAL enumerates physical PCMs in this form, alongside arbitrary plugin hints.
pub(crate) fn alsa_card(id: &str) -> Result<&str, RouteError> {
    alsa_pcm(id).map(|(card, _)| card)
}

pub(crate) fn alsa_pcm(id: &str) -> Result<(&str, u32), RouteError> {
    let (card, pcm) = id
        .strip_prefix("hw:CARD=")
        .and_then(|id| id.split_once(",DEV="))
        .ok_or(RouteError::Indirect)?;
    let pcm = pcm.parse().map_err(|_| RouteError::Indirect)?;
    if card.is_empty() || card.contains(',') {
        return Err(RouteError::Indirect);
    }
    // snd_card_get_index reads one or two digits with %i. Only 00..07
    // are unambiguous zero-padded indices. Longer tokens can be card IDs.
    let card = match card.as_bytes() {
        [b'0', b'0'..=b'7'] => &card[1..],
        _ => card,
    };
    Ok((card, pcm))
}
