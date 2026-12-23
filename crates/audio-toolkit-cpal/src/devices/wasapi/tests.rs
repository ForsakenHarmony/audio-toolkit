use super::{Interface, WasapiEndpoint};
use crate::devices::{Device, Host, RouteError};
use audio_toolkit_measurement::RequiredChannels;
use cpal::{
    DeviceDirection, InterfaceType, SampleFormat, SupportedBufferSize, SupportedStreamConfigRange,
};

const CHANNELS: RequiredChannels = RequiredChannels {
    highest_input: 1,
    highest_output: 0,
};

impl WasapiEndpoint {
    pub(crate) fn fixture(direction: DeviceDirection, unit: u128, arrival: u64) -> Self {
        Self {
            direction,
            interface: Interface {
                container: unit,
                parent: format!("adapter-{unit}"),
                arrival,
            },
        }
    }
}

fn endpoint(id: &str, direction: DeviceDirection, unit: u128) -> Device {
    let layout = SupportedStreamConfigRange::new(
        2,
        48_000,
        48_000,
        SupportedBufferSize::Range { min: 480, max: 480 },
        SampleFormat::F32,
    );
    Device {
        id: id.into(),
        name: "USB Audio".into(),
        interface: InterfaceType::Unknown,
        wasapi: Some(WasapiEndpoint::fixture(direction, unit, 42)),
        input: Ok(vec![layout]),
        output: Ok(vec![layout]),
    }
}

#[test]
fn identical_devices_pair_only_on_the_same_interface() {
    let host = Host::new(
        "WASAPI",
        vec![
            endpoint("mic", DeviceDirection::Input, 1),
            endpoint("speakers", DeviceDirection::Output, 1),
            endpoint("other", DeviceDirection::Output, 2),
        ],
    );

    let route = host.route("mic", "speakers", 48_000, CHANNELS).unwrap();
    let other = host.route("mic", "other", 48_000, CHANNELS);

    assert_eq!(route.config.input_device, "mic");
    assert_eq!(route.config.output_device, "speakers");
    assert_eq!(route.channels, CHANNELS);
    assert_eq!(other, Err(RouteError::DifferentInterfaces));
}

#[test]
fn direction_is_required_even_if_loopback_formats_are_advertised() {
    let host = Host::new(
        "WASAPI",
        vec![
            endpoint("mic", DeviceDirection::Input, 1),
            endpoint("speakers", DeviceDirection::Output, 1),
            endpoint("another", DeviceDirection::Output, 1),
            endpoint("unknown", DeviceDirection::Unknown, 1),
        ],
    );

    for (input, output) in [
        ("speakers", "mic"),
        ("speakers", "another"),
        ("mic", "mic"),
        ("unknown", "speakers"),
        ("mic", "unknown"),
    ] {
        assert!(
            host.route(input, output, 48_000, CHANNELS).is_err(),
            "{input} to {output}"
        );
    }
}

#[test]
fn shared_container_alone_cannot_verify_a_pair() {
    let mut host = Host::new(
        "WASAPI",
        vec![
            endpoint("mic", DeviceDirection::Input, 1),
            endpoint("speakers", DeviceDirection::Output, 1),
        ],
    );
    host.devices[1].wasapi.as_mut().unwrap().interface.parent = "other".into();

    let conflict = host.route("mic", "speakers", 48_000, CHANNELS);
    host.devices[0].wasapi = None;
    let missing = host.route("mic", "speakers", 48_000, CHANNELS);

    assert_eq!(conflict, Err(RouteError::UnverifiedWasapi));
    assert_eq!(missing, Err(RouteError::UnverifiedWasapi));
}

#[test]
fn verified_pair_still_requires_the_project_rate_and_selected_channels() {
    let host = Host::new(
        "WASAPI",
        vec![
            endpoint("mic", DeviceDirection::Input, 1),
            endpoint("speakers", DeviceDirection::Output, 1),
        ],
    );

    let rate = host.route("mic", "speakers", 96_000, CHANNELS);
    let channel = host.route(
        "mic",
        "speakers",
        48_000,
        RequiredChannels {
            highest_output: 2,
            ..CHANNELS
        },
    );

    assert_eq!(rate, Err(RouteError::Rate("Input", 96_000)));
    assert_eq!(channel, Err(RouteError::Channel("Output", 3, 48_000)));
}
