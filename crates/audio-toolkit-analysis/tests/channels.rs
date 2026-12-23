#[path = "../../audio-toolkit-measurement/tests/common/channels.rs"]
mod channels;
mod common;

use audio_toolkit_analysis::{AnalysisError, ChannelRole, SweepAnalysis};
use audio_toolkit_measurement::{FakeConnection, SweepCapture};
use channels::microphone_and_loopback;
use common::{loopback, settings};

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
