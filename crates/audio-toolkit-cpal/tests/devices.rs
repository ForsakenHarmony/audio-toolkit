use audio_toolkit_cpal::devices::{channel_count, Capabilities, Device, Host, RouteError};
use audio_toolkit_measurement::RequiredChannels;
use cpal::{
    ErrorKind, InterfaceType, SampleFormat, SupportedBufferSize, SupportedStreamConfigRange,
};

fn stereo() -> SupportedStreamConfigRange {
    SupportedStreamConfigRange::new(
        2,
        44_100,
        48_000,
        SupportedBufferSize::Range { min: 32, max: 512 },
        SampleFormat::F32,
    )
}

fn device(id: &str) -> Device {
    Device {
        id: id.into(),
        name: "USB Audio".into(),
        pipewire: None,
        alsa: Some(Default::default()),
        wasapi: None,
        interface: InterfaceType::Usb,
        input: Ok(vec![stereo()]),
        output: Ok(vec![stereo()]),
    }
}

const CHANNELS: RequiredChannels = RequiredChannels {
    highest_input: 1,
    highest_output: 0,
};

#[cfg(target_os = "linux")]
#[test]
#[ignore = "CI supplies isolated ALSA and PipeWire configurations"]
fn alsa_discovery_and_pipewire_rescan() {
    use std::{process::Command, thread, time::Duration};

    let discover = || pollster::block_on(audio_toolkit_cpal::devices::discover()).unwrap();
    let hosts = discover();

    let pipewire = hosts.iter().find(|h| h.name == "PipeWire").unwrap();
    assert!(pipewire.devices.is_empty());
    assert!(!pipewire.warnings.is_empty());
    let alsa = hosts.iter().find(|h| h.name == "ALSA").unwrap();
    assert!(alsa.warnings.is_empty(), "{:?}", alsa.warnings);
    // The test configuration maps this ID to a null PCM. Exercise both
    // capability queries without requiring physical hardware on the runner.
    let fixture = alsa
        .devices
        .iter()
        .find(|d| d.id == "hw:CARD=AtkFixture,DEV=0")
        .unwrap();
    assert!(!fixture.input.as_ref().unwrap().is_empty());
    assert!(!fixture.output.as_ref().unwrap().is_empty());

    // Keep the same process so a cached negative socket lookup is observable.
    let mut server = Command::new("pipewire").spawn().unwrap();
    let sink = (0..50).find_map(|_| {
        thread::sleep(Duration::from_millis(100));
        discover()
            .into_iter()
            .find(|host| host.name == "PipeWire")?
            .devices
            .into_iter()
            .find(|device| device.id == "atk-test-sink")
    });
    let _ = server.kill();
    server.wait().unwrap();

    let sink = sink.expect("rescan should discover the PipeWire sink");
    // Virtual sinks are discoverable but never eligible for a sweep.
    assert!(sink.output.unwrap().is_empty());
    assert!(sink.input.unwrap().is_empty());
}

#[test]
fn shared_device_preserves_the_requested_rate_and_stream_capabilities() {
    let host = Host::new("CoreAudio", vec![device("uid")]);

    let route = host.route("uid", "uid", 48_000, CHANNELS).unwrap();

    assert_eq!(route.config.host, "CoreAudio");
    assert_eq!(route.config.input_device, "uid");
    assert_eq!(route.config.output_device, "uid");
    assert_eq!(route.config.rate_hz, 48_000);
    assert_eq!(route.input.channels(), 2);
    assert_eq!(route.input.sample_format(), SampleFormat::F32);
    assert_eq!(route.output.sample_rate(), 48_000);
    assert_eq!(
        route.output.buffer_size(),
        &SupportedBufferSize::Range { min: 32, max: 512 }
    );
}

fn split(host: &str, input: &str, output: &str) -> Host {
    let mut mic = device(input);
    mic.output = Ok(vec![]);
    let mut speakers = device(output);
    speakers.input = Ok(vec![]);

    Host::new(host, vec![mic, speakers])
}

#[test]
fn busy_alsa_directions_remain_listed_but_require_a_successful_probe_to_route() {
    let input = "hw:CARD=1,DEV=0";
    let output = "hw:CARD=1,DEV=2";
    let mut host = split("ALSA", input, output);
    host.devices[0].input = Err(ErrorKind::DeviceBusy.into());
    host.devices[1].output = Err(ErrorKind::DeviceBusy.into());

    assert!(host.devices[0].has_input());
    assert!(!host.devices[0].has_output());
    assert!(!host.devices[1].has_input());
    assert!(host.devices[1].has_output());
    assert_eq!(channel_count(&host.devices[0].input, 48_000), 0);
    assert!(matches!(
        host.route(input, output, 48_000, CHANNELS),
        Err(RouteError::Capabilities("Input", _))
    ));

    host.devices[0].input = Ok(vec![stereo()]);
    assert!(matches!(
        host.route(input, output, 48_000, CHANNELS),
        Err(RouteError::Capabilities("Output", _))
    ));

    host.devices[1].output = Ok(vec![stereo()]);
    assert!(host.route(input, output, 48_000, CHANNELS).is_ok());
}

#[test]
fn a_failed_query_alone_does_not_establish_a_device_direction() {
    let mut pcm = device("hw:CARD=1,DEV=2");
    pcm.input = Err(ErrorKind::UnsupportedOperation.into());
    pcm.output = Err(ErrorKind::PermissionDenied.into());
    assert!(!pcm.has_input());
    assert!(!pcm.has_output());

    let mut plugin = device("default");
    plugin.alsa = None;
    plugin.output = Err(ErrorKind::DeviceBusy.into());
    assert!(!plugin.has_output());
}

#[test]
fn only_direct_alsa_devices_on_one_card_can_form_a_split_route() {
    let input = "hw:CARD=1,DEV=0";
    let output = "hw:CARD=1,DEV=2";
    let host = split("ALSA", input, output);

    let route = host.route(input, output, 44_100, CHANNELS).unwrap();

    assert_eq!(route.config.input_device, input);
    assert_eq!(route.config.output_device, output);

    for other in [
        "hw:CARD=10,DEV=0",
        "plughw:CARD=1,DEV=2",
        "default",
        "hw:CARD=1,DEV=",
    ] {
        let host = split("ALSA", input, other);

        assert!(
            host.route(input, other, 44_100, CHANNELS).is_err(),
            "{other}"
        );
    }
}

#[test]
fn matching_names_and_rates_never_identify_hardware_or_turn_render_into_capture() {
    for name in ["CoreAudio", "WASAPI"] {
        let host = split(name, "capture", "render");

        let error = host
            .route("capture", "render", 48_000, CHANNELS)
            .unwrap_err();

        assert!(error.to_string().contains("cannot confirm"), "{error}");
    }

    // Even if loopback formats are reported for a render device.
    let render = Host::new("WASAPI", vec![device("render")]);

    assert!(render.route("render", "render", 48_000, CHANNELS).is_err());

    let mut aggregate = device("aggregate");
    aggregate.interface = InterfaceType::Aggregate;
    let host = Host::new("CoreAudio", vec![aggregate]);

    assert!(host
        .route("aggregate", "aggregate", 48_000, CHANNELS)
        .is_err());
}

#[test]
fn a_shared_core_audio_uid_accepts_intentional_loopbacks_and_unknown_device_types() {
    for interface in [InterfaceType::Virtual, InterfaceType::Unknown] {
        let mut device = device("uid");
        device.interface = interface;
        let host = Host::new("CoreAudio", vec![device]);

        let route = host.route("uid", "uid", 48_000, CHANNELS).unwrap();

        assert_eq!(route.config.input_device, "uid");
        assert_eq!(route.config.output_device, "uid");
    }
}

fn with_caps(direction: &str, caps: Capabilities) -> Host {
    let mut device = device("uid");
    match direction {
        "Input" => device.input = caps,
        "Output" => device.output = caps,
        _ => unreachable!(),
    }
    Host::new("CoreAudio", vec![device])
}

fn layout(channels: u16, rate: u32, buffer: SupportedBufferSize) -> SupportedStreamConfigRange {
    SupportedStreamConfigRange::new(channels, rate, rate, buffer, SampleFormat::I16)
}

#[test]
fn each_direction_needs_one_layout_covering_both_channel_and_project_rate() {
    for direction in ["Input", "Output"] {
        let caps = Ok(vec![stereo(), layout(4, 96_000, *stereo().buffer_size())]);
        assert_eq!(channel_count(&caps, 48_000), 2);
        assert_eq!(channel_count(&caps, 96_000), 4);
        let host = with_caps(direction, caps);

        let error = host
            .route(
                "uid",
                "uid",
                48_000,
                RequiredChannels {
                    highest_input: if direction == "Input" { 2 } else { 0 },
                    highest_output: if direction == "Output" { 2 } else { 0 },
                },
            )
            .unwrap_err();

        assert_eq!(error, RouteError::Channel(direction, 3, 48_000));
    }
}

#[test]
fn missing_capabilities_block_either_direction() {
    for direction in ["Input", "Output"] {
        for missing in [
            Ok(vec![]),
            Err(ErrorKind::DeviceBusy.into()),
            Ok(vec![layout(2, 48_000, SupportedBufferSize::Unknown)]),
            Ok(vec![layout(
                2,
                48_000,
                SupportedBufferSize::Range { min: 128, max: 32 },
            )]),
        ] {
            let host = with_caps(direction, missing);

            let error = host.route("uid", "uid", 48_000, CHANNELS).unwrap_err();

            assert!(matches!(error, RouteError::Capabilities(side, _) if side == direction));
        }
    }
}

#[test]
fn no_rate_fallback_on_either_side() {
    for direction in ["Input", "Output"] {
        let host = with_caps(
            direction,
            Ok(vec![layout(2, 44_100, *stereo().buffer_size())]),
        );

        let error = host.route("uid", "uid", 48_000, CHANNELS).unwrap_err();

        assert_eq!(error, RouteError::Rate(direction, 48_000));
        assert!(host.route("uid", "uid", 44_100, CHANNELS).is_ok());
    }
}

#[test]
fn stale_or_ambiguous_device_ids_are_unusable() {
    let host = Host::new("CoreAudio", vec![device("dup"), device("dup")]);

    for id in ["dup", "gone"] {
        assert!(host.route(id, id, 48_000, CHANNELS).is_err());
    }
}

#[test]
fn incomplete_layouts_explain_why_a_reported_rate_or_channel_is_blocked() {
    for direction in ["Input", "Output"] {
        for other in [
            layout(2, 44_100, *stereo().buffer_size()),
            layout(1, 48_000, *stereo().buffer_size()),
        ] {
            let caps = Ok(vec![other, layout(2, 48_000, SupportedBufferSize::Unknown)]);
            assert!(channel_count(&caps, 48_000) < 2);
            let host = with_caps(direction, caps);

            let error = host
                .route(
                    "uid",
                    "uid",
                    48_000,
                    RequiredChannels {
                        highest_input: 1,
                        highest_output: 1,
                    },
                )
                .unwrap_err();

            assert!(error.to_string().contains("buffer"), "{error}");
        }
    }
}

#[test]
fn alsa_pairs_zero_padded_indices_without_rewriting_device_ids() {
    let input = "hw:CARD=01,DEV=0";
    let output = "hw:CARD=1,DEV=2";
    let host = split("ALSA", input, output);

    let route = host.route(input, output, 48_000, CHANNELS).unwrap();

    assert_eq!(route.config.input_device, input);
    assert_eq!(route.config.output_device, output);
}

#[test]
fn alsa_does_not_guess_at_ambiguous_indices_or_symbolic_ids() {
    for (a, b) in [("08", "8"), ("001", "1"), ("01USB", "1USB")] {
        let input = format!("hw:CARD={a},DEV=0");
        let output = format!("hw:CARD={b},DEV=2");
        let host = split("ALSA", &input, &output);

        let result = host.route(&input, &output, 48_000, CHANNELS);

        assert!(matches!(result, Err(RouteError::DifferentCardIds)));
    }
}

#[test]
fn direct_alsa_devices_can_share_a_symbolic_card_id() {
    let input = "hw:CARD=PCH,DEV=0";
    let output = "hw:CARD=PCH,DEV=2";
    let host = split("ALSA", input, output);

    let route = host.route(input, output, 48_000, CHANNELS).unwrap();

    assert_eq!(route.config.input_device, input);
    assert_eq!(route.config.output_device, output);
}

#[test]
fn named_and_numeric_alsa_card_ids_may_describe_the_same_interface() {
    let named = "hw:CARD=PCH,DEV=0";
    let numeric = "hw:CARD=0,DEV=1";
    for (input, output) in [(named, numeric), (numeric, named)] {
        let host = split("ALSA", input, output);

        let error = host.route(input, output, 48_000, CHANNELS).unwrap_err();

        assert!(error.to_string().contains("numeric"), "{error}");
    }
}

#[test]
fn route_prefers_high_resolution_pcm_over_the_first_alsa_format() {
    let id = "hw:CARD=1,DEV=0";
    let mut device = device(id);
    let layouts = [SampleFormat::U8, SampleFormat::I16, SampleFormat::I32].map(|format| {
        SupportedStreamConfigRange::new(2, 48_000, 48_000, *stereo().buffer_size(), format)
    });
    device.input = Ok(layouts.to_vec());
    device.output = Ok(layouts[..2].to_vec());
    let host = Host::new("ALSA", vec![device]);

    let route = host.route(id, id, 48_000, CHANNELS).unwrap();

    assert_eq!(route.input.sample_format(), SampleFormat::I32);
    assert_eq!(route.output.sample_format(), SampleFormat::I16);
}

#[test]
fn eight_bit_output_cannot_play_the_quietest_sweep() {
    for format in [SampleFormat::I8, SampleFormat::U8] {
        let caps = Ok(vec![SupportedStreamConfigRange::new(
            2,
            48_000,
            48_000,
            *stereo().buffer_size(),
            format,
        )]);
        let host = with_caps("Output", caps);

        let result = host.route("uid", "uid", 48_000, CHANNELS);

        assert!(matches!(result, Err(RouteError::Capabilities("Output", _))));
    }
}

#[test]
fn higher_precision_cannot_displace_a_usable_period() {
    let too_large = SupportedStreamConfigRange::new(
        2,
        48_000,
        48_000,
        SupportedBufferSize::Range {
            min: 16_384,
            max: 32_768,
        },
        SampleFormat::I32,
    );
    let compatible = layout(2, 48_000, *stereo().buffer_size());
    let host = with_caps("Input", Ok(vec![too_large, compatible]));

    let route = host.route("uid", "uid", 48_000, CHANNELS).unwrap();

    assert_eq!(route.input.sample_format(), SampleFormat::I16);
}

#[test]
fn pipewire_names_alone_never_authorize_a_pair_or_sink_monitor() {
    let source = "alsa_input.usb-interface";
    let sink = "alsa_output.usb-interface";
    let host = Host::new("PipeWire", vec![device(source), device(sink)]);

    for input in [source, sink] {
        let error = host.route(input, sink, 48_000, CHANNELS).unwrap_err();

        assert_eq!(error, RouteError::UnverifiedPipeWire);
    }
}

fn pipewire_pair() -> Host {
    use audio_toolkit_cpal::devices::{DeviceDirection, PipeWireNode};
    let mut host = split("PipeWire", "source", "sink");
    host.devices[0].pipewire =
        PipeWireNode::new(DeviceDirection::Input, "api.alsa.pcm.source", "hw:2,0");
    host.devices[1].pipewire =
        PipeWireNode::new(DeviceDirection::Duplex, "api.alsa.pcm.sink", "hw:2,1");
    host
}

#[test]
fn pipewire_can_pair_a_card_only_sink_with_an_explicit_source_on_that_card() {
    use audio_toolkit_cpal::devices::{DeviceDirection, PipeWireNode};
    let mut host = pipewire_pair();
    let sink = |address| PipeWireNode::new(DeviceDirection::Duplex, "api.alsa.pcm.sink", address);
    host.devices[1].pipewire = sink("hw:2");

    let route = host.route("source", "sink", 48_000, CHANNELS).unwrap();
    assert_eq!(route.config.output_device, "sink");

    host.devices[1].pipewire = sink("hw:2,0");
    assert_ne!(
        route,
        host.route("source", "sink", 48_000, CHANNELS).unwrap()
    );
    host.devices[1].pipewire = sink("hw:3");
    assert_eq!(
        host.route("source", "sink", 48_000, CHANNELS),
        Err(RouteError::DifferentInterfaces)
    );

    for invalid in [
        "hw:", "hw:,0", "hw:2,", "hw:02", "hw:2,01", "hw:2,0,1", "front:2",
    ] {
        assert!(sink(invalid).is_none(), "{invalid}");
    }
}

#[test]
fn an_identified_pipewire_sink_with_unavailable_formats_is_only_listed_for_output() {
    let mut host = pipewire_pair();
    for device in &mut host.devices {
        device.alsa = None;
    }
    let sink = &mut host.devices[1];
    sink.input = Err(ErrorKind::UnsupportedConfig.into());
    sink.output = Err(ErrorKind::UnsupportedConfig.into());

    assert!(sink.has_output());
    assert!(!sink.has_input());
    assert_eq!(channel_count(&sink.output, 48_000), 0);
    assert!(matches!(
        host.route("source", "sink", 48_000, CHANNELS),
        Err(RouteError::Capabilities("Output", _))
    ));
}

#[test]
fn experimental_pipewire_requires_a_source_and_sink_on_one_direct_card() {
    use audio_toolkit_cpal::devices::{DeviceDirection, PipeWireNode};
    let mut host = pipewire_pair();

    let route = host.route("source", "sink", 48_000, CHANNELS).unwrap();

    assert_eq!(route.config.input_device, "source");
    assert_eq!(route.config.output_device, "sink");
    assert_eq!(
        host.route("source", "sink", 96_000, CHANNELS),
        Err(RouteError::PipeWireRate("Input", 96_000))
    );

    host.devices[1].interface = InterfaceType::Pci;
    assert_eq!(
        host.route("source", "sink", 48_000, CHANNELS),
        Err(RouteError::DifferentInterfaces)
    );
    host.devices[1].interface = InterfaceType::Usb;

    let original = host.devices[1].alsa.take();
    assert_eq!(
        host.route("source", "sink", 48_000, CHANNELS),
        Err(RouteError::UnverifiedAlsa)
    );
    host.devices[1].alsa = original;

    for id in ["input_default", "unknown", "sink.monitor"] {
        host.devices[0].id = id.into();
        assert_eq!(
            host.route(id, "sink", 48_000, CHANNELS),
            Err(RouteError::UnverifiedPipeWire)
        );
    }
    host.devices[0].id = "source".into();
    host.devices.push(device("source"));
    assert_eq!(
        host.route("source", "sink", 48_000, CHANNELS),
        Err(RouteError::Device("Input"))
    );
    host.devices.pop();

    for (direction, factory, path) in [
        (DeviceDirection::Duplex, "api.alsa.pcm.sink", "hw:2,0"),
        (DeviceDirection::Duplex, "api.alsa.pcm.source", "hw:2,0"),
        (DeviceDirection::Input, "api.alsa.pcm.source", "hw:3,0"),
        (DeviceDirection::Input, "api.alsa.pcm.source", "plug:hw:2,0"),
        (DeviceDirection::Input, "api.alsa.pcm.source", "hw:2,0,1"),
        (DeviceDirection::Input, "support.null-audio-sink", "hw:2,0"),
    ] {
        host.devices[0].pipewire = PipeWireNode::new(direction, factory, path);
        assert!(host.route("source", "sink", 48_000, CHANNELS).is_err());
    }
}

#[test]
fn alsa_requires_a_known_card_registration_for_both_directions() {
    let input = "hw:CARD=1,DEV=0";
    let output = "hw:CARD=1,DEV=2";
    let mut host = split("ALSA", input, output);
    host.devices[1].alsa = None;

    assert_eq!(
        host.route(input, output, 48_000, CHANNELS),
        Err(RouteError::UnverifiedAlsa)
    );

    host.devices[0].alsa = None;
    assert_eq!(
        host.route(input, output, 48_000, CHANNELS),
        Err(RouteError::UnverifiedAlsa)
    );
}
