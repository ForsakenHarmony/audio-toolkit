mod common;

use audio_toolkit_measurement::{
    AnalysisError, Channel, ChannelRole, FakeBackend, FakeConnection, Progress, SweepAnalysis,
    SweepCapture, SweepCaptureSettings,
};
use common::{loopback, settings};

fn microphone_and_loopback() -> (SweepCaptureSettings, FakeBackend) {
    let mut request = settings();
    request.inputs.push(Channel {
        index: 0,
        description: "Line in".into(),
    });

    let mut backend = loopback();
    backend.connections.push(FakeConnection {
        output: 2,
        input: 0,
        delay_frames: 3,
        impulse: vec![0.5],
    });

    (request, backend)
}

#[test]
fn the_controller_needs_no_audio_handles_or_progress_callback() {
    let (request, mut backend) = microphone_and_loopback();
    let job = SweepCapture::new(request);
    let control = job.control();
    assert_eq!(control.progress(), Progress::Ready);

    let worker = std::thread::spawn(move || job.run(&mut backend));
    let recording = worker.join().unwrap().unwrap();
    control.stop();
    assert_eq!(control.progress(), Progress::Recorded);

    let [microphone, line_in] = recording.inputs() else {
        panic!("expected both channels")
    };

    assert_eq!(line_in.channel.description, "Line in");
    assert_eq!(microphone.channel.description, "Mic");
    assert_eq!(microphone.samples, recording.playback().samples);
    assert_eq!(line_in.samples.len(), microphone.samples.len());

    for (x, y) in microphone.samples.iter().zip(&line_in.samples[3..]) {
        assert_eq!(*y, *x * 0.5);
    }
}

#[test]
fn the_same_recording_can_measure_the_microphone_or_the_loopback() {
    let (request, mut backend) = microphone_and_loopback();
    let recording = SweepCapture::new(request).run(&mut backend).unwrap();

    let line_in = SweepAnalysis::new(0).analyze(&recording).unwrap();
    let microphone = SweepAnalysis::new(1).analyze(&recording).unwrap();

    assert!(std::sync::Arc::ptr_eq(
        line_in.source(),
        microphone.source()
    ));

    // The device indices are deliberately in the opposite order to the recording.
    assert_eq!(
        line_in.channel(ChannelRole::Measurement),
        &recording.inputs()[1].channel
    );
    assert_eq!(
        microphone.channel(ChannelRole::Measurement),
        &recording.inputs()[0].channel
    );

    for result in [&line_in, &microphone] {
        assert_eq!(
            result.channel(ChannelRole::Reference),
            &recording.playback().output
        );
    }

    assert!((line_in.impulse()[3].relative_amplitude - 0.5).abs() < 0.001);
    assert!((microphone.impulse()[0].relative_amplitude - 1.0).abs() < 0.001);

    assert!(matches!(
        SweepAnalysis::new(2).analyze(&recording),
        Err(AnalysisError::MissingInput(2))
    ));
}

#[test]
fn stop_before_start_is_terminal_and_does_not_open_the_device() {
    let job = SweepCapture::new(settings());
    let control = job.control();
    control.stop();

    let mut invalid = loopback();
    invalid.config.rate_hz = 0;

    assert!(matches!(
        job.run(&mut invalid),
        Err(audio_toolkit_measurement::CaptureError::Cancelled)
    ));
    assert_eq!(control.progress(), Progress::Cancelled);
}

#[test]
fn a_truncated_channel_does_not_invalidate_its_neighbor() {
    let mut request = settings();
    let mut second = request.inputs[0].clone();
    second.index = 0;
    request.inputs.push(second);

    let mut backend = loopback();
    backend.connections.push(FakeConnection {
        output: 2,
        input: 0,
        delay_frames: 48_000,
        impulse: vec![40.],
    });

    let recording = SweepCapture::new(request).run(&mut backend).unwrap();

    assert!(recording.inputs()[1].reached_full_scale);
    assert!(!recording.inputs()[0].reached_full_scale);

    assert!(matches!(
        SweepAnalysis::new(0).analyze(&recording),
        Err(AnalysisError::Truncated)
    ));
    assert!(SweepAnalysis::new(1).analyze(&recording).is_ok());
}
