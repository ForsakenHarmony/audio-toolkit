#[path = "common/input.rs"]
mod adapter;
mod common;

use std::{cell::Cell, rc::Rc, time::Duration};

use adapter::input;
use audio_toolkit_measurement::{CaptureError, FakeError, Progress, SweepCapture};
use common::{loopback, settings};

#[test]
fn incomplete_input_never_becomes_a_recording() {
    let mut short = input(|_, frames| Ok(frames - 1));
    let job = SweepCapture::new(settings());
    let control = job.control();

    let result = job.run(&mut short);

    assert_eq!(control.progress(), Progress::Failed);
    assert!(matches!(
        result,
        Err(CaptureError::FrameCount { actual, expected }) if actual + 1 == expected
    ));
}

#[test]
fn retained_input_identifies_the_channel_and_stream_timing() {
    let mut timed = input(|_, frames| Ok(frames));
    timed.on_prepare =
        Box::new(|streams| streams.input.device_description = "USB interface".into());

    let mut request = settings();
    request.inputs[0].description = "Line in".into();

    let source = SweepCapture::new(request.clone()).run(&mut timed).unwrap();

    let [input] = source.inputs() else {
        panic!("expected one input")
    };

    assert_eq!(source.config().input_device, "in");
    assert_eq!(source.streams().input.device_description, "USB interface");
    assert_eq!(input.channel, request.inputs[0]);
    assert_eq!(input.samples, source.playback().samples);
    assert_eq!(
        source.streams().input.first_sample_time,
        Some(Duration::from_secs(3))
    );
    assert_eq!(
        source.streams().output.first_sample_time,
        Some(Duration::from_secs(4))
    );
}

#[test]
fn a_controller_can_stop_a_worker_without_owning_the_stream() {
    use std::sync::mpsc;

    let (tx, rx) = mpsc::sync_channel(0);
    let capture = SweepCapture::new(settings());
    let control = capture.control();

    let worker = std::thread::spawn(move || {
        let mut backend = input(move |_, frames| {
            let (resume, wait) = mpsc::sync_channel(0);
            tx.send(resume).unwrap();
            wait.recv().unwrap();
            Ok(frames)
        });

        capture.run(&mut backend)
    });

    let resume = rx.recv().unwrap();
    assert!(matches!(control.progress(), Progress::Recording { .. }));

    control.stop();
    assert_eq!(control.progress(), Progress::Stopping);

    drop(rx);
    resume.send(()).unwrap();

    assert!(matches!(
        worker.join().unwrap(),
        Err(CaptureError::Cancelled)
    ));
    assert_eq!(control.progress(), Progress::Cancelled);

    let next = SweepCapture::new(settings());
    control.stop();
    assert!(next.run(&mut loopback()).is_ok());
}

#[test]
fn stop_after_the_last_input_only_preserves_the_recording_once_finishing() {
    for stop_in_drain in [true, false] {
        let capture = SweepCapture::new(settings());
        let control = capture.control();
        let mut first = true;
        let mut backend = input(move |block, frames| {
            if first {
                block.samples[1] = -1.;
                block.check_float_samples();
                first = false;
            }
            Ok(frames)
        });
        let draining = control.clone();
        backend.on_drain = Rc::new(move || {
            assert!(
                matches!(draining.progress(), Progress::Recording {frames, total} if frames == total)
            );
            if stop_in_drain {
                draining.stop();
            }
        });
        let closed = Rc::new(Cell::new(None));
        let observed = closed.clone();
        let closing = control.clone();
        backend.on_close = Rc::new(move || {
            observed.set(Some(closing.progress()));
            closing.stop();
        });

        let result = capture.run(&mut backend);

        if stop_in_drain {
            assert_eq!(closed.get(), Some(Progress::Stopping));
            assert!(matches!(result, Err(CaptureError::Cancelled)));
            assert_eq!(control.progress(), Progress::Cancelled);
        } else {
            assert_eq!(closed.get(), Some(Progress::Finishing));
            assert_eq!(control.progress(), Progress::Recorded);
            let recording = result.unwrap();
            let input = &recording.inputs()[0];
            assert!(input.reached_full_scale);
            assert_eq!(input.samples[0], -1.);
            assert_eq!(input.samples[1..], recording.playback().samples[1..]);
        }
    }
}

#[test]
fn known_minimum_latency_must_fit_the_tail_before_playback() {
    let mut backend = input(|_, _| panic!("must reject before playback"));
    backend.on_prepare = Box::new(|streams| streams.minimum_round_trip_frames = Some(24_001));

    assert!(matches!(
        SweepCapture::new(settings()).run(&mut backend),
        Err(CaptureError::TailTooShort {
            tail: 24_000,
            minimum: 24_001
        })
    ));

    for minimum in [Some(24_000), None] {
        let mut backend = input(|_, frames| Ok(frames));
        backend.on_prepare = Box::new(move |streams| streams.minimum_round_trip_frames = minimum);

        let recording = SweepCapture::new(settings()).run(&mut backend).unwrap();
        assert_eq!(recording.streams().minimum_round_trip_frames, minimum);
    }
}

#[test]
fn stop_during_preparation_playback_or_tail_closes_the_stream_before_retry() {
    // At 48 kHz, the sweep plays from 0.1 to 5.1 seconds and the tail ends at 5.6.
    for stop_after in [0, 48_000, 48_000 * 53 / 10] {
        let job = SweepCapture::new(settings());
        let control = job.control();
        let during_audio = control.clone();
        let mut backend = input(move |_, frames| {
            assert!(
                stop_after != 0 || during_audio.progress() == Progress::Cancelled,
                "exchange before retry despite cancellation during preparation"
            );
            if let Progress::Recording {
                frames: accepted, ..
            } = during_audio.progress()
            {
                if accepted >= stop_after {
                    during_audio.stop();
                }
            }
            Ok(frames)
        });
        let preparing = control.clone();
        backend.on_prepare = Box::new(move |_| {
            if stop_after == 0 && preparing.progress() == Progress::Preparing {
                preparing.stop();
            }
        });
        let closed = observe_close(&mut backend, &control);

        let result = job.run(&mut backend);

        assert!(matches!(result, Err(CaptureError::Cancelled)));
        assert_eq!(closed.get(), Some(Progress::Stopping));
        assert_eq!(control.progress(), Progress::Cancelled);
        let retry = SweepCapture::new(settings()).run(&mut backend).unwrap();
        assert_eq!(retry.inputs()[0].samples, retry.playback().samples);
    }
}

fn observe_close<F>(
    backend: &mut adapter::Input<F>,
    control: &audio_toolkit_measurement::CaptureControl,
) -> Rc<Cell<Option<Progress>>> {
    let closed = Rc::new(Cell::new(None));
    let observed = closed.clone();
    let control = control.clone();
    backend.on_close = Rc::new(move || observed.set(Some(control.progress())));
    closed
}

#[test]
fn setup_failure_releases_the_stream_without_playing_and_allows_retry() {
    let job = SweepCapture::new(settings());
    let control = job.control();
    let setup = control.clone();
    let mut backend = input(move |_, frames| {
        assert_eq!(setup.progress(), Progress::Failed, "exchange before retry");
        Ok(frames)
    });
    backend.on_prepare = Box::new(|streams| streams.input.rate_hz = 44_100);
    let closed = observe_close(&mut backend, &control);

    let result = job.run(&mut backend);

    assert!(matches!(result, Err(CaptureError::Configuration(_))));
    assert_eq!(closed.get(), Some(Progress::Preparing));
    assert_eq!(control.progress(), Progress::Failed);

    backend.on_prepare = Box::new(|_| {});
    let next = SweepCapture::new(settings()).run(&mut backend).unwrap();
    assert_eq!(next.inputs()[0].samples, next.playback().samples);
}

#[test]
fn a_backend_error_discards_partial_input_and_allows_retry() {
    let blocks = Rc::new(Cell::new(0));
    let mut backend = input(move |_, frames| {
        blocks.set(blocks.get() + 1);
        if blocks.get() == 2 {
            return Err(FakeError::BlockSize);
        }
        Ok(frames)
    });

    let job = SweepCapture::new(settings());
    let control = job.control();
    let closed = observe_close(&mut backend, &control);

    assert!(matches!(
        job.run(&mut backend),
        Err(CaptureError::Backend(FakeError::BlockSize))
    ));
    assert!(matches!(closed.get(), Some(Progress::Recording {frames, ..}) if frames > 0));
    assert_eq!(control.progress(), Progress::Failed);

    let next = SweepCapture::new(settings()).run(&mut backend).unwrap();
    assert_eq!(next.inputs()[0].samples, next.playback().samples);
    assert_eq!(control.progress(), Progress::Failed);
}

#[test]
fn native_full_scale_flag_survives_later_quiet_blocks() {
    // The adapter reports a native i16 maximum below 1.0 after conversion.
    let mut first = true;
    let mut backend = input(move |block, frames| {
        block.copy_converted((0..block.samples.len()).map(|i| {
            if first && i == 1 {
                (32_767.0 / 32_768.0, true)
            } else {
                (0., false)
            }
        }));
        first = false;
        Ok(frames)
    });
    backend.on_prepare = Box::new(|streams| streams.input.format = "i16".into());

    let recording = SweepCapture::new(settings()).run(&mut backend).unwrap();

    let input = &recording.inputs()[0];
    assert_eq!(input.samples[0], 32_767.0 / 32_768.0);
    assert!(input.samples[1..].iter().all(|&sample| sample == 0.0));
    assert!(input.reached_full_scale);
}
