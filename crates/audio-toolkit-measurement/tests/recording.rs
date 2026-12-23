use std::time::Duration;

use audio_toolkit_measurement::{
    Channel, DuplexConfig, DuplexInfo, RecordedInput, RecordingError, StreamInfo, SweepPlayback,
    SweepRecording, SweepSettings,
};

struct Parts {
    config: DuplexConfig,
    streams: DuplexInfo,
    playback: SweepPlayback,
    inputs: Vec<RecordedInput>,
}

impl Parts {
    fn recording(self) -> Result<SweepRecording, RecordingError> {
        SweepRecording::from_samples(self.config, self.streams, self.playback, self.inputs)
    }
}

fn parts() -> Parts {
    let config = DuplexConfig {
        host: "Test".into(),
        input_device: "in".into(),
        output_device: "out".into(),
        rate_hz: 1000,
    };
    let stream = StreamInfo {
        device_description: "Interface".into(),
        rate_hz: config.rate_hz,
        channels: 2,
        format: "i16".into(),
        buffer_frames: Some(64),
        first_sample_time: Some(Duration::from_secs(3)),
    };
    let streams = DuplexInfo {
        input: stream.clone(),
        output: stream,
        minimum_round_trip_frames: Some(128),
    };
    let sweep = SweepSettings::default()
        .generator(config.rate_hz)
        .unwrap()
        .sweep();
    let playback = SweepPlayback {
        output: Channel {
            index: 1,
            description: "Speaker".into(),
        },
        sweep,
        samples: vec![0.; sweep.frames()],
    };
    let inputs = [1, 0].map(|index| RecordedInput {
        channel: Channel {
            index,
            description: format!("Mic {index}"),
        },
        samples: vec![0.; sweep.frames()],
        reached_full_scale: false,
        truncated: false,
    });
    Parts {
        config,
        streams,
        playback,
        inputs: inputs.into(),
    }
}

#[test]
fn every_input_must_cover_exactly_the_playback_frames() {
    for length in [0, 5599, 5601] {
        let mut data = parts();
        data.inputs[1].samples.resize(length, 0.);

        let result = data.recording();

        assert!(matches!(result, Err(RecordingError::InputLength {
            index: 0, expected: 5600, actual
        }) if actual == length));
    }
}

#[test]
fn rejects_inconsistent_playback_and_stream_rates() {
    let mut data = parts();
    data.playback.samples.pop();
    assert!(matches!(
        data.recording(),
        Err(RecordingError::PlaybackLength { .. })
    ));

    let mut data = parts();
    data.config.rate_hz = 2000;
    data.streams.input.rate_hz = 2000;
    data.streams.output.rate_hz = 2000;
    assert!(matches!(
        data.recording(),
        Err(RecordingError::Configuration(_))
    ));

    let mut data = parts();
    data.streams.input.rate_hz += 1;
    assert!(matches!(
        data.recording(),
        Err(RecordingError::Configuration(_))
    ));
}

#[test]
fn rejects_missing_duplicate_or_unavailable_channels() {
    let mut data = parts();
    data.playback.output.index = 2;
    assert!(matches!(
        data.recording(),
        Err(RecordingError::Configuration(_))
    ));

    let mut data = parts();
    data.inputs[1].channel.index = 2;
    assert!(matches!(
        data.recording(),
        Err(RecordingError::Configuration(_))
    ));

    let mut data = parts();
    data.inputs[1].channel.index = 1;
    assert!(matches!(
        data.recording(),
        Err(RecordingError::InvalidInputs)
    ));

    let mut data = parts();
    data.inputs.clear();
    assert!(matches!(
        data.recording(),
        Err(RecordingError::InvalidInputs)
    ));
}
