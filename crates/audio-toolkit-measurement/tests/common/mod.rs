use audio_toolkit_measurement::{
    Channel, DuplexConfig, FakeBackend, FakeConnection, InputChannel, InputSource,
    SweepCaptureSettings, SweepSettings,
};

pub fn settings() -> SweepCaptureSettings {
    SweepCaptureSettings {
        stream: DuplexConfig {
            host: "Test host".into(),
            input_device: "in".into(),
            output_device: "out".into(),
            rate_hz: 48_000,
        },
        output: Channel {
            description: "Speakers".into(),
            index: 2,
        },
        inputs: vec![InputChannel {
            channel: Channel {
                description: "Mic".into(),
                index: 1,
            },
            source: InputSource::Microphone,
        }],
        sweep: SweepSettings::default(),
    }
}

pub fn loopback() -> FakeBackend {
    FakeBackend {
        config: settings().stream,
        output_channels: 4,
        input_channels: 2,
        connections: vec![FakeConnection {
            output: 2,
            input: 1,
            delay_frames: 0,
            impulse: vec![1.],
        }],
    }
}
