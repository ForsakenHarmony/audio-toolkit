use super::*;

use audio_toolkit_cpal::devices::{
    Device, DeviceDirection, InterfaceType, PipeWireNode, SampleFormat, SupportedBufferSize,
    SupportedStreamConfigRange,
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
    let layouts = vec![layout(4, 44_100), layout(2, 44_100)];
    let mut source = device("USB capture", layouts.clone(), vec![]);
    source.pipewire = PipeWireNode::new(DeviceDirection::Input, "api.alsa.pcm.source", "hw:2,0");
    let mut sink = device("USB playback", vec![], layouts);
    sink.pipewire = PipeWireNode::new(DeviceDirection::Duplex, "api.alsa.pcm.sink", "hw:2,0");
    Ok(vec![
        Host::new(
            "CoreAudio",
            vec![device(
                "USB",
                vec![layout(2, 44_100), layout(1, 48_000)],
                vec![layout(4, 44_100), layout(16, 48_000)],
            )],
        ),
        Host::new(
            "WASAPI",
            vec![
                device("capture", vec![layout(2, 48_000)], vec![]),
                device("render", vec![], vec![layout(2, 48_000)]),
            ],
        ),
        Host::new("PipeWire", vec![source, sink]),
    ])
}
