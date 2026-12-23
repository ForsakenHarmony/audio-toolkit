mod common;

use audio_toolkit_measurement::{CaptureError, ConfigurationError, SweepCapture};
use common::{loopback, settings};

#[test]
fn only_the_selected_path_reaches_the_recording() {
    let mut fake = loopback();
    let mut request = settings();

    let recording = SweepCapture::new(request.clone()).run(&mut fake).unwrap();

    assert_eq!(recording.config(), &request.stream);
    assert_eq!(recording.playback().output, request.output);

    let [input] = recording.inputs() else {
        panic!("expected one input")
    };
    assert_eq!(input.channel, request.inputs[0]);

    let sweep = recording.playback().sweep;
    assert_eq!(sweep.settings(), request.sweep);
    assert_eq!(input.samples, recording.playback().samples);
    assert_eq!(input.samples.len(), 268_800);

    let streams = recording.streams();
    assert_eq!(streams.input.channels, 2);
    assert_eq!(streams.output.channels, 4);
    assert_eq!(streams.input.format, "f32");
    assert_eq!(streams.input.rate_hz, 48_000);
    assert_eq!(streams.output.rate_hz, 48_000);
    assert_eq!(streams.input.first_sample_time, None);

    for (output, input) in [(0, 1), (2, 0)] {
        request.output.index = output;
        request.inputs[0].index = input;

        let silent = SweepCapture::new(request.clone()).run(&mut fake).unwrap();
        assert!(silent.inputs()[0].samples.iter().all(|&x| x == 0.));
    }
}

#[test]
fn rejects_unavailable_channels_and_rate_changes() {
    let reject = |out, input, rate| {
        let mut request = settings();
        request.output.index = out;
        request.inputs[0].index = input;
        request.stream.rate_hz = rate;
        SweepCapture::new(request).run(&mut loopback()).unwrap_err()
    };

    assert!(matches!(
        reject(4, 0, 48_000),
        CaptureError::Configuration(ConfigurationError::Channel {
            direction: "output",
            ..
        })
    ));

    assert!(matches!(
        reject(0, 2, 48_000),
        CaptureError::Configuration(ConfigurationError::Channel {
            direction: "input",
            ..
        })
    ));

    assert!(matches!(
        reject(2, 1, 44_100),
        CaptureError::Configuration(ConfigurationError::Rate {
            actual: 48_000,
            expected: 44_100,
            ..
        })
    ));
}

#[test]
fn fake_applies_a_delayed_fir_and_keeps_a_full_scale_warning() {
    let mut fake = loopback();
    fake.connections[0].delay_frames = 37;
    fake.connections[0].impulse = vec![40., 0., -5.];

    let recording = SweepCapture::new(settings()).run(&mut fake).unwrap();
    let input = &recording.inputs()[0].samples;
    let output = &recording.playback().samples;

    assert!(input[..37].iter().all(|&x| x == 0.));
    for i in 39..input.len() {
        assert_eq!(input[i], 40. * output[i - 37] - 5. * output[i - 39]);
    }
    assert!(recording.inputs()[0].reached_full_scale);

    fake.connections[0].delay_frames = 268_800;
    let silent = SweepCapture::new(settings()).run(&mut fake).unwrap();
    assert!(silent.inputs()[0].samples.iter().all(|&x| x == 0.));
    assert!(!silent.inputs()[0].reached_full_scale);
}

#[test]
fn the_same_channel_numbers_on_another_device_are_not_connected() {
    let mut fake = loopback();

    let mut other_input = settings();
    other_input.stream.input_device = "other".into();

    let mut other_output = settings();
    other_output.stream.output_device = "other".into();

    let mut other_host = settings();
    other_host.stream.host = "other".into();

    for request in [other_input, other_output, other_host] {
        let recording = SweepCapture::new(request.clone()).run(&mut fake).unwrap();
        assert!(recording.inputs()[0].samples.iter().all(|&x| x == 0.));
    }
}

#[test]
fn rejects_empty_or_duplicate_inputs_before_playback() {
    let mut empty = settings();
    empty.inputs.clear();

    let mut duplicate = settings();
    duplicate.inputs.push(duplicate.inputs[0].clone());

    for request in [empty, duplicate] {
        let result = SweepCapture::new(request).run(&mut loopback());

        assert!(matches!(
            result,
            Err(CaptureError::Configuration(
                ConfigurationError::InvalidInputs
            ))
        ));
    }
}

#[test]
fn excessive_channel_counts_fail_before_allocating_the_recording() {
    let mut request = settings();
    let mut fake = loopback();

    request.inputs = (0..256)
        .map(|index| {
            let mut input = request.inputs[0].clone();
            input.index = index;
            input
        })
        .collect();
    fake.input_channels = 256;

    assert!(matches!(
        SweepCapture::new(request).run(&mut fake),
        Err(CaptureError::RecordingTooLarge)
    ));
}
