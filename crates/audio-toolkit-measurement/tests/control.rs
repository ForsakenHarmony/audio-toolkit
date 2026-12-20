mod common;

use audio_toolkit_measurement::{
    AnalysisError, Channel, FakeBackend, FakeConnection, InputChannel, InputSource, Progress,
    SweepAnalysis, SweepCapture, SweepCaptureSettings,
};
use common::{loopback, settings};

fn microphone_and_loopback() -> (SweepCaptureSettings, FakeBackend) {
    let mut request = settings();
    request.inputs.push(InputChannel {
        channel: Channel {
            index: 0,
            description: "Line in".into(),
        },
        source: InputSource::ElectricalLoopback,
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

    assert_eq!(line_in.source, InputSource::ElectricalLoopback);
    assert_eq!(microphone.source, InputSource::Microphone);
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
    assert_eq!(line_in.response_input_index(), 0);
    assert_eq!(microphone.response_input_index(), 1);
    assert!((line_in.impulse[3].relative_amplitude - 0.5).abs() < 0.001);
    assert!((microphone.impulse[0].relative_amplitude - 1.0).abs() < 0.001);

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
    second.channel.index = 0;
    request.inputs.push(second);

    let mut backend = loopback();
    backend.connections.push(FakeConnection {
        output: 2,
        input: 0,
        delay_frames: 48_000,
        impulse: vec![40.],
    });

    let recording = SweepCapture::new(request).run(&mut backend).unwrap();

    assert!(recording.inputs()[1].clipped());
    assert!(!recording.inputs()[0].clipped());

    assert!(matches!(
        SweepAnalysis::new(0).analyze(&recording),
        Err(AnalysisError::Truncated)
    ));
    assert!(SweepAnalysis::new(1).analyze(&recording).is_ok());
}
