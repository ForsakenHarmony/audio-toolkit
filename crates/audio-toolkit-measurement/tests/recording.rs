use std::time::Duration;

use audio_toolkit_measurement::{
    require_matching_sample_rates, Channel, ConfigurationError, DuplexConfig, DuplexInfo,
    InputRecording, RecordedInput, RecordingError, StreamInfo, SweepPlayback, SweepRecording,
    SweepSettings,
};

struct Parts {
    config: DuplexConfig,
    streams: DuplexInfo,
    playback: SweepPlayback,
    inputs: Vec<RecordedInput>,
}

impl Parts {
    fn input_recording(self) -> Result<InputRecording, RecordingError> {
        InputRecording::new(
            self.config.host,
            self.config.input_device,
            self.streams.input,
            self.inputs,
        )
    }

    fn recording(self) -> Result<SweepRecording, RecordingError> {
        SweepRecording::from_samples(self.config, self.streams, self.playback, self.inputs)
    }
}

fn parts() -> Parts {
    parts_at_rate(1000)
}

fn parts_at_rate(rate_hz: u32) -> Parts {
    let config = DuplexConfig {
        host: "Test".into(),
        input_device: "in".into(),
        output_device: "out".into(),
        rate_hz,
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
fn combining_buffers_requires_matching_recording_rates() {
    let left = parts_at_rate(44_100).recording().unwrap();
    let right = parts_at_rate(96_000).recording().unwrap();
    let repeat = parts_at_rate(44_100).recording().unwrap();

    let mismatch = require_matching_sample_rates(("Left", &left), ("Right", &right));
    let matched = require_matching_sample_rates(("Left", &left), ("Repeat", &repeat));

    assert_eq!(
        mismatch.unwrap_err().to_string(),
        "This operation requires matching sample rates. Left was recorded at 44100 Hz and Right at 96000 Hz."
    );
    assert_eq!(matched, Ok(()));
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
fn rejects_incomplete_playback() {
    let mut data = parts();
    data.playback.samples.pop();

    let result = data.recording();

    assert!(matches!(
        result,
        Err(RecordingError::PlaybackLength {
            expected: 5600,
            actual: 5599
        })
    ));
}

#[test]
fn rejects_a_sweep_at_a_different_rate_from_both_streams() {
    let mut data = parts();
    data.config.rate_hz = 2000;
    data.streams.input.rate_hz = 2000;
    data.streams.output.rate_hz = 2000;

    let result = data.recording();

    assert!(matches!(
        result,
        Err(RecordingError::Configuration(ConfigurationError::Rate {
            direction: "sweep",
            actual: 1000,
            expected: 2000
        }))
    ));
}

#[test]
fn identifies_the_stream_with_a_mismatched_rate() {
    for direction in ["input", "output"] {
        let mut data = parts();
        if direction == "input" {
            data.streams.input.rate_hz = 2000;
        } else {
            data.streams.output.rate_hz = 2000;
        }

        let error = data.recording().unwrap_err();

        assert_eq!(
            error,
            RecordingError::Configuration(ConfigurationError::Rate {
                direction,
                actual: 2000,
                expected: 1000
            })
        );
    }
}

#[test]
fn rejects_unavailable_input_and_output_channels() {
    for direction in ["input", "output"] {
        let mut data = parts();
        if direction == "input" {
            data.inputs[1].channel.index = 2;
        } else {
            data.playback.output.index = 2;
        }

        let error = data.recording().unwrap_err();

        assert_eq!(
            error,
            RecordingError::Configuration(ConfigurationError::Channel {
                direction,
                index: 2,
                channels: 2
            })
        );
    }
}

#[test]
fn rejects_missing_or_duplicate_inputs() {
    let mut duplicate = parts();
    duplicate.inputs[1].channel.index = 1;
    let mut empty = parts();
    empty.inputs.clear();

    for data in [empty, duplicate] {
        let error = data.recording().unwrap_err();

        assert_eq!(
            error,
            RecordingError::Configuration(ConfigurationError::InvalidInputs)
        );
    }
}

#[test]
fn input_only_recordings_require_distinct_channels_on_the_stream() {
    let mut empty = parts();
    empty.inputs.clear();
    let mut duplicate = parts();
    duplicate.inputs[0].channel.index = 0;
    let mut unavailable = parts();
    unavailable.inputs[0].channel.index = 2;

    for data in [empty, duplicate] {
        assert_eq!(
            data.input_recording().unwrap_err(),
            RecordingError::Configuration(ConfigurationError::InvalidInputs)
        );
    }
    assert_eq!(
        unavailable.input_recording().unwrap_err(),
        RecordingError::Configuration(ConfigurationError::Channel {
            direction: "input",
            index: 2,
            channels: 2,
        })
    );
}

#[test]
fn input_only_recordings_require_a_rate_and_complete_aligned_frames() {
    let mut no_rate = parts();
    no_rate.streams.input.rate_hz = 0;
    let mut empty = parts();
    for input in &mut empty.inputs {
        input.samples.clear();
    }
    let mut short = parts();
    short.inputs[1].samples.pop();

    for data in [no_rate, empty] {
        assert_eq!(
            data.input_recording().unwrap_err(),
            RecordingError::EmptyInput
        );
    }
    assert_eq!(
        short.input_recording().unwrap_err(),
        RecordingError::InputLength {
            index: 0,
            expected: 5600,
            actual: 5599
        }
    );
}
