mod common;
use audio_toolkit_measurement::{capture, CaptureError, ConfigurationError, Progress};
use common::{loopback, settings};

#[test]
fn only_the_selected_path_reaches_the_recording() {
    let mut fake = loopback();
    let mut request = settings();
    let mut progress = Vec::new();
    let recording = capture(&mut fake, &request, |event| progress.push(event)).unwrap();
    assert_eq!(recording.path(), &request.path);
    assert_eq!(recording.sweep().settings(), request.sweep);
    assert_eq!(recording.samples(), recording.sweep().samples());
    assert_eq!(recording.samples().len(), 268_800);
    let streams = recording.streams();
    assert_eq!(streams.input.channels, 2);
    assert_eq!(streams.output.channels, 4);
    assert_eq!(streams.input.format, "f32");
    assert_eq!(streams.input.rate_hz, 48_000);
    assert_eq!(streams.output.rate_hz, 48_000);
    assert_eq!(streams.input.first_sample_time, None);
    assert_eq!(progress.first(), Some(&Progress::Preparing));
    assert_eq!(
        progress.last(),
        Some(&Progress::Recording {
            frames: 268_800,
            total: 268_800
        })
    );

    for (output, input) in [(0, 1), (2, 0)] {
        request.path.output.index = output;
        request.path.input.index = input;
        let silent = capture(&mut fake, &request, |_| {}).unwrap();
        assert!(silent.samples().iter().all(|&x| x == 0.));
    }
}

#[test]
fn rejects_unavailable_channels_and_rate_changes() {
    let reject = |out, input, rate| {
        let mut request = settings();
        request.path.output.index = out;
        request.path.input.index = input;
        request.project_rate_hz = rate;
        capture(&mut loopback(), &request, |_| {}).unwrap_err()
    };
    assert!(matches!(
        reject(4, 0, 48_000),
        CaptureError::Transport(ConfigurationError::Channel {
            direction: "output",
            ..
        })
    ));
    assert!(matches!(
        reject(0, 2, 48_000),
        CaptureError::Transport(ConfigurationError::Channel {
            direction: "input",
            ..
        })
    ));
    assert!(matches!(
        reject(2, 1, 44_100),
        CaptureError::Transport(ConfigurationError::Rate {
            actual: 48_000,
            expected: 44_100,
            ..
        })
    ));
}

#[test]
fn fake_applies_a_delayed_fir_and_keeps_a_clipping_warning() {
    let mut fake = loopback();
    fake.delay_frames = 37;
    fake.impulse = vec![40., 0., -5.];
    let recording = capture(&mut fake, &settings(), |_| {}).unwrap();
    let input = recording.samples();
    let output = recording.sweep().samples();
    assert!(input[..37].iter().all(|&x| x == 0.));
    for i in 39..input.len() {
        assert_eq!(input[i], 40. * output[i - 37] - 5. * output[i - 39]);
    }
    assert!(recording.clipped());
    fake.delay_frames = usize::MAX;
    let silent = capture(&mut fake, &settings(), |_| {}).unwrap();
    assert!(silent.samples().iter().all(|&x| x == 0.));
    assert!(!silent.clipped());
}

#[test]
fn the_same_channel_numbers_on_another_device_are_not_connected() {
    let mut fake = loopback();
    let mut other_input = settings();
    other_input.path.input.device_id = "other".into();
    let mut other_output = settings();
    other_output.path.output.device_id = "other".into();
    let mut other_host = settings();
    other_host.path.host = "other".into();
    for request in [other_input, other_output, other_host] {
        let recording = capture(&mut fake, &request, |_| {}).unwrap();
        assert!(recording.samples().iter().all(|&x| x == 0.));
    }
}
