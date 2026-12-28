use super::*;

use audio_toolkit_cpal::devices::{
    Device, DeviceDirection, ErrorKind, InterfaceType, PipeWireNode, SampleFormat,
    SupportedBufferSize, SupportedStreamConfigRange,
};

fn layout(channels: u16, rate: u32) -> SupportedStreamConfigRange {
    SupportedStreamConfigRange::new(
        channels,
        rate,
        rate,
        SupportedBufferSize::Range { min: 32, max: 512 },
        SampleFormat::F32,
    )
}

pub(super) async fn discover() -> io::Result<Vec<Host>> {
    Ok(hosts())
}

fn hosts() -> Vec<Host> {
    let device = |id: &str, input, output| Device {
        name: id.into(),
        id: id.into(),
        pipewire: None,
        alsa: None,
        wasapi: None,
        interface: InterfaceType::Usb,
        input: Ok(input),
        output: Ok(output),
    };
    let mut usb = device(
        "usb-42",
        vec![layout(2, 44_100), layout(1, 48_000)],
        vec![layout(4, 44_100), layout(16, 48_000)],
    );
    usb.name = "USB".into();
    let layouts = vec![layout(4, 44_100), layout(2, 44_100)];
    let mut source = device("USB capture", layouts.clone(), vec![]);
    source.pipewire = PipeWireNode::new(DeviceDirection::Input, "api.alsa.pcm.source", "hw:2,0");
    let mut sink = device("USB playback", vec![], layouts);
    sink.pipewire = PipeWireNode::new(DeviceDirection::Duplex, "api.alsa.pcm.sink", "hw:2");
    let mut analog = device("hw:CARD=1,DEV=0", vec![layout(2, 48_000)], vec![]);
    analog.name = "Analog".into();
    analog.alsa = Some(Default::default());
    analog.output = Err(ErrorKind::DeviceBusy.into());
    vec![
        Host::new("CoreAudio", vec![usb]),
        Host::new(
            "WASAPI",
            vec![
                device("capture", vec![layout(2, 48_000)], vec![]),
                device("render", vec![], vec![layout(2, 48_000)]),
            ],
        ),
        Host::new("PipeWire", vec![source, sink]),
        Host::new("ALSA", vec![analog]),
    ]
}

fn cable() -> Setup {
    Setup {
        devices: Devices::Hardware(Hardware {
            input: Some(0),
            output: Some(0),
            ..Hardware::default()
        }),
        input: 1,
        output: 2,
        rate_hz: 44_100,
        ..Setup::default()
    }
}

#[test]
fn saved_routing_follows_the_device_after_both_lists_move() {
    let mut scan = hosts();
    let saved = cable().routing(&scan).unwrap();
    let mut other = hosts().remove(0).devices.remove(0);
    other.id = "usb-99".into();
    scan[0].devices.insert(0, other);
    scan.reverse();

    let matched = Setup::matched(&saved, &scan).unwrap();
    let route = matched.route(&scan).unwrap();

    assert_eq!(route.config.input_device, "usb-42");
    assert_eq!(route.config.output_device, "usb-42");
    assert_eq!(route.config.rate_hz, 44_100);
    assert_eq!((matched.input, matched.output), (1, 2));
}

#[test]
fn saved_routing_requires_unambiguous_identity_and_current_capabilities() {
    let saved = cable().routing(&hosts()).unwrap();
    let mut scan = hosts();
    assert!(Setup::matched(&saved, &[]).is_none());
    scan[0].devices[0].id = "replacement".into();
    assert!(Setup::matched(&saved, &scan).is_none());

    let mut scan = hosts();
    scan[0].devices.push(hosts().remove(0).devices.remove(0));
    assert!(Setup::matched(&saved, &scan).is_none());

    let mut scan = hosts();
    scan[0].devices[0].output = Ok(vec![layout(2, 44_100)]);
    assert!(Setup::matched(&saved, &scan).is_none());
    scan[0].devices[0].output = Ok(vec![layout(4, 48_000)]);
    assert!(Setup::matched(&saved, &scan).is_none());

    let mut scan = hosts();
    scan.push(hosts().remove(0));
    assert!(Setup::matched(&saved, &scan).is_none());
}

fn alsa_scan(name: &str) -> Vec<Host> {
    let mut host = hosts().into_iter().find(|h| h.name == "ALSA").unwrap();
    host.devices[0].name = name.into();
    host.devices[0].output = Ok(vec![layout(2, 48_000)]);
    vec![host]
}

fn alsa_setup() -> Setup {
    Setup {
        devices: Devices::Hardware(Hardware {
            input: Some(0),
            output: Some(0),
            ..Hardware::default()
        }),
        ..Setup::default()
    }
}

#[test]
fn an_identical_alsa_scan_still_requires_a_device_choice() {
    let setup = alsa_setup();
    let saved = setup.routing(&alsa_scan("Analog")).unwrap();

    let scan = alsa_scan("Analog");

    assert!(setup.route(&scan).is_ok());
    assert_eq!(setup.routing(&scan).unwrap(), saved);
    assert!(Setup::matched(&saved, &scan).is_none());
}

#[test]
fn saved_routing_never_trusts_a_reused_alsa_card_number() {
    let setup = alsa_setup();
    let saved = setup.routing(&alsa_scan("Analog")).unwrap();
    let mut disconnected = alsa_scan("Analog");
    disconnected[0].devices[0].alsa = None;
    assert!(setup.route(&disconnected).is_err());
    assert!(Setup::matched(&saved, &disconnected).is_none());

    let replacement = alsa_scan("USB Mixer");

    let device = &replacement[0].devices[0];
    let input = saved.input.as_ref().unwrap();
    assert_eq!(device.id, input.device_id);
    assert_ne!(device.name, input.device_name);
    assert!(setup.route(&replacement).is_ok());
    assert!(Setup::matched(&saved, &replacement).is_none());
}
