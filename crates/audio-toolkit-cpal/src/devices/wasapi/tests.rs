use super::Properties;
use crate::devices::{Device, Host, RouteError};
use audio_toolkit_measurement::RequiredChannels;
use cpal::{
    DeviceDirection, InterfaceType, SampleFormat, SupportedBufferSize, SupportedStreamConfigRange,
};

const CHANNELS: RequiredChannels = RequiredChannels {
    highest_input: 1,
    highest_output: 0,
};

fn properties(unit: u128) -> Properties {
    Properties {
        container: unit,
        parent_container: unit,
        usb_media: true,
        local: false,
        parent: format!("adapter-{unit}"),
        arrival: 42,
    }
}

fn endpoint(id: &str, direction: DeviceDirection, unit: u128) -> Device {
    let layout = SupportedStreamConfigRange::new(
        2,
        48_000,
        48_000,
        SupportedBufferSize::Range { min: 256, max: 256 },
        SampleFormat::F32,
    );
    Device {
        id: id.into(),
        name: "USB Audio".into(),
        interface: InterfaceType::Unknown,
        pipewire: None,
        alsa: None,
        wasapi: properties(unit).endpoint(direction),
        input: Ok(vec![layout]),
        output: Ok(vec![layout]),
    }
}

impl Host {
    pub(crate) fn wasapi_fixture(arrival: u64) -> Self {
        let mut devices = vec![
            endpoint("mic", DeviceDirection::Input, 1),
            endpoint("speakers", DeviceDirection::Output, 1),
        ];
        for device in &mut devices {
            device.wasapi.as_mut().unwrap().interface.arrival = arrival;
        }
        Self::new("WASAPI", devices)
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

    for (input, output, error) in [
        ("speakers", "mic", RouteError::Loopback),
        ("speakers", "another", RouteError::Loopback),
        ("mic", "mic", RouteError::Loopback),
        ("unknown", "speakers", RouteError::UnverifiedWasapi),
        ("mic", "unknown", RouteError::UnverifiedWasapi),
    ] {
        assert_eq!(
            host.route(input, output, 48_000, CHANNELS),
            Err(error),
            "{input} to {output}"
        );
    }
}

#[test]
fn shared_container_alone_cannot_verify_a_pair() {
    let mut host = Host::wasapi_fixture(42);
    host.devices[1].wasapi.as_mut().unwrap().interface.parent = "other".into();

    let conflict = host.route("mic", "speakers", 48_000, CHANNELS);
    host.devices[0].wasapi = None;
    let missing = host.route("mic", "speakers", 48_000, CHANNELS);

    assert_eq!(conflict, Err(RouteError::UnverifiedWasapi));
    assert_eq!(missing, Err(RouteError::UnverifiedWasapi));
}

#[test]
fn verified_pair_still_requires_the_project_rate_and_selected_channels() {
    let host = Host::wasapi_fixture(42);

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

#[test]
fn incomplete_or_nonphysical_parent_evidence_disables_the_pair() {
    // Both endpoints must agree so a mismatch cannot mask an invalid property.
    let cases: [fn(&mut Properties); 6] = [
        |p| {
            p.container = 0;
            p.parent_container = 0;
        },
        |p| p.parent_container = 2,
        |p| p.usb_media = false,
        |p| p.local = true,
        |p| p.parent.clear(),
        |p| p.arrival = 0,
    ];
    for invalidate in cases {
        let endpoint = |direction| {
            let mut evidence = properties(1);
            invalidate(&mut evidence);
            evidence.endpoint(direction)
        };
        let mut host = Host::wasapi_fixture(42);
        host.devices[0].wasapi = endpoint(DeviceDirection::Input);
        host.devices[1].wasapi = endpoint(DeviceDirection::Output);

        let route = host.route("mic", "speakers", 48_000, CHANNELS);

        assert_eq!(route, Err(RouteError::UnverifiedWasapi));
    }
}

#[test]
fn conversion_only_playback_rates_do_not_satisfy_the_project_rate() {
    let mut host = Host::wasapi_fixture(42);
    let layouts = [48_000, 96_000].map(|rate| {
        SupportedStreamConfigRange::new(
            2,
            rate,
            rate,
            SupportedBufferSize::Range { min: 256, max: 256 },
            SampleFormat::F32,
        )
    });
    host.devices[0].input = Ok(layouts.to_vec());
    host.devices[1].output = Ok(crate::devices::discovery::reported_rate_layouts(
        48_000,
        layouts.into_iter(),
    ));

    let route = host.route("mic", "speakers", 96_000, CHANNELS);

    assert_eq!(route, Err(RouteError::Rate("Output", 96_000)));
    assert!(host.route("mic", "speakers", 48_000, CHANNELS).is_ok());
}
