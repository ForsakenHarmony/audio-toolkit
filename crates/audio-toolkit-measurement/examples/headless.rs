use audio_toolkit_measurement::{
    Capture, CaptureSettings, Channel, FakeBackend, FakeConnection, InputChannel, InputRole,
    StreamConfig, SweepAnalysis, SweepSettings,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let stream = StreamConfig {
        host: "Fake".into(),
        input_device: "in".into(),
        output_device: "out".into(),
        rate_hz: 48_000,
    };
    let mut backend = FakeBackend {
        config: stream.clone(),
        input_channels: 1,
        output_channels: 1,
        connections: vec![FakeConnection {
            output: 0,
            input: 0,
            delay_frames: 48,
            impulse: vec![0.5],
        }],
    };
    let capture = Capture::new(CaptureSettings {
        stream,
        output: Channel {
            description: "Line out".into(),
            index: 0,
        },
        inputs: vec![InputChannel {
            channel: Channel {
                description: "Line in".into(),
                index: 0,
            },
            role: InputRole::ElectricalLoopback,
        }],
        sweep: SweepSettings::default(),
    });

    // A local or remote command handler can keep this handle and call
    // control.stop() while the worker owns the devices.
    let control = capture.control();
    let worker = std::thread::spawn(move || capture.run(&mut backend));
    let recording = worker.join().expect("capture worker panicked")?;
    println!(
        "{:?} {} frames",
        control.progress(),
        recording.playback().len()
    );

    let measurement = SweepAnalysis::new(0).analyze(&recording)?;
    let peak = measurement
        .impulse
        .iter()
        .max_by(|a, b| {
            a.relative_amplitude
                .abs()
                .total_cmp(&b.relative_amplitude.abs())
        })
        .expect("a sweep produces at least one impulse sample");
    println!(
        "Peak at {:.3} ms with relative amplitude {:.3}",
        peak.seconds * 1000.,
        peak.relative_amplitude
    );
    Ok(())
}
