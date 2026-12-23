#[path = "common/channels.rs"]
mod channels;
mod common;

use audio_toolkit_measurement::{Progress, SweepCapture};
use channels::microphone_and_loopback;
use common::{loopback, settings};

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
