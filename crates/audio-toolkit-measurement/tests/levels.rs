#[path = "common/input.rs"]
mod adapter;
mod common;

use adapter::input;
use audio_toolkit_measurement::{CaptureError, Channel, Progress, SweepCapture};
use common::{loopback, settings};
use std::time::Duration;

#[test]
fn playback_and_loopback_report_the_selected_level() {
    let mut request = settings();
    request.sweep.tail = Duration::ZERO;
    request.sweep.peak_dbfs = -12.;
    let job = SweepCapture::new(request);
    let control = job.control();
    let mut backend = loopback();
    backend.connections[0].impulse = vec![-0.5];

    job.run(&mut backend).unwrap();
    let update = control.snapshot();

    assert!((update.playback.dbfs() + 12.).abs() < 0.01);
    assert!((update.inputs[0].peak.dbfs() + 18.0206).abs() < 0.01);
}

#[test]
fn progress_reports_the_previous_block_in_selection_order_and_keeps_brief_hits() {
    let mut request = settings();
    request.inputs.push(Channel {
        index: 0,
        description: "Line".into(),
    });
    let job = SweepCapture::new(request);
    let control = job.control();
    let reader = control.clone();
    let mut seen = 0;
    let mut backend = input(move |block, frames| {
        let update = reader.snapshot();
        if seen == 1 {
            assert_eq!(update.playback.amplitude(), 0.);
            assert_eq!(update.inputs[0].peak.amplitude(), 1.25);
            assert_eq!(update.inputs[0].full_scale_blocks, 1);
            assert_eq!(update.inputs[1].peak.amplitude(), 0.5);
            assert_eq!(update.inputs[1].full_scale_blocks, 0);
        }
        block.samples.fill(0.);
        if seen == 0 {
            block.samples[..2].copy_from_slice(&[0.5, -1.25]);
        }
        block.check_float_samples();
        seen += 1;
        Ok(frames)
    });

    let recording = job.run(&mut backend).unwrap();
    let update = control.snapshot();

    assert_eq!(update.progress, Progress::Recorded);
    assert_eq!(update.inputs[0].peak.amplitude(), 0.);
    assert_eq!(update.inputs[0].full_scale_blocks, 1);
    assert_eq!(update.inputs[1].full_scale_blocks, 0);
    assert_eq!(recording.inputs()[0].samples[0], -1.25);
    assert!(recording.inputs()[0].reached_full_scale);
    assert!(!recording.inputs()[1].reached_full_scale);
}

#[test]
fn stop_during_the_last_exchange_discards_the_recording_but_keeps_the_hit() {
    let job = SweepCapture::new(settings());
    let control = job.control();
    let stop = control.clone();
    let mut backend = input(move |block, count| {
        let Progress::Recording { frames, total } = stop.progress() else {
            unreachable!()
        };
        if frames + count == total {
            *block.samples.last_mut().unwrap() = -1.;
            block.check_float_samples();
            stop.stop();
        }
        Ok(count)
    });

    let result = job.run(&mut backend);
    let update = control.snapshot();

    assert!(matches!(result, Err(CaptureError::Cancelled)));
    assert_eq!(update.progress, Progress::Cancelled);
    assert_eq!(update.inputs[0].full_scale_blocks, 1);
    assert_eq!(update.inputs[0].peak.amplitude(), 1.);
}
