mod common;

use audio_toolkit_measurement::{
    AnalysisError, Capture, Channel, FakeConnection, InputChannel, InputRole, Progress,
    SweepAnalysis,
};
use common::{loopback, settings};

#[test]
fn the_controller_needs_no_audio_handles_or_progress_callback() {
    let mut request = settings();
    request.inputs.push(InputChannel {
        channel: Channel {
            index: 0,
            description: "Reference".into(),
        },
        role: InputRole::ElectricalLoopback,
    });

    let job = Capture::new(request);
    let control = job.control();
    assert_eq!(control.progress(), Progress::Ready);

    let worker = std::thread::spawn(move || {
        let mut backend = loopback();
        backend.connections.push(FakeConnection {
            output: 2,
            input: 0,
            delay_frames: 3,
            impulse: vec![0.5],
        });

        job.run(&mut backend)
    });

    let recording = worker.join().unwrap().unwrap();
    control.stop();
    assert_eq!(control.progress(), Progress::Recorded);

    let [microphone, reference] = recording.inputs() else {
        panic!("expected both channels")
    };

    let measurement = SweepAnalysis::new(0).analyze(&recording).unwrap();
    assert_eq!(measurement.input_index(), 0);
    assert!((measurement.impulse[3].relative_amplitude - 0.5).abs() < 0.001);

    assert!(matches!(
        SweepAnalysis::new(2).analyze(&recording),
        Err(AnalysisError::MissingInput(2))
    ));

    assert_eq!(reference.role, InputRole::ElectricalLoopback);
    assert_eq!(microphone.role, InputRole::Microphone);
    assert_eq!(microphone.samples, recording.playback());
    assert_eq!(reference.samples.len(), microphone.samples.len());

    for (x, y) in microphone.samples.iter().zip(&reference.samples[3..]) {
        assert_eq!(*y, *x * 0.5);
    }
}

#[test]
fn stop_before_start_is_terminal_and_does_not_open_the_device() {
    let job = Capture::new(settings());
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

    let recording = Capture::new(request).run(&mut backend).unwrap();

    assert!(recording.inputs()[1].clipped());
    assert!(!recording.inputs()[0].clipped());

    assert!(matches!(
        SweepAnalysis::new(0).analyze(&recording),
        Err(AnalysisError::Truncated)
    ));
    assert!(SweepAnalysis::new(1).analyze(&recording).is_ok());
}
