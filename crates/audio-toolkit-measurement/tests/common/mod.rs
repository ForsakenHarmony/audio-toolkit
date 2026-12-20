use audio_toolkit_measurement::{
    CaptureSettings, Channel, FakeTransport, InputRole, MeasurementPath, SweepSettings,
};

pub fn settings() -> CaptureSettings {
    CaptureSettings {
        project_rate_hz: 48_000,
        path: MeasurementPath {
            host: "Test host".into(),
            output: Channel {
                device_id: "out".into(),
                description: "Speakers".into(),
                index: 2,
            },
            input: Channel {
                device_id: "in".into(),
                description: "Mic".into(),
                index: 1,
            },
            input_role: InputRole::Microphone,
        },
        sweep: SweepSettings::default(),
    }
}

pub fn loopback() -> FakeTransport {
    FakeTransport {
        rate_hz: 48_000,
        output_channels: 4,
        input_channels: 2,
        from_output: 2,
        to_input: 1,
        delay_frames: 0,
        impulse: vec![1.],
    }
}
