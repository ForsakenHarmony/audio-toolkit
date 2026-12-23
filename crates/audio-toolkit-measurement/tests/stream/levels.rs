use super::{input, settings};
use audio_toolkit_measurement::{Channel, InputSample, Progress, SweepCapture};
use std::time::Duration;

#[test]
fn playback_and_loopback_report_the_selected_level() {
    let mut request = settings();
    request.sweep.tail = Duration::ZERO;
    request.sweep.peak_dbfs = -12.;
    let job = SweepCapture::new(request);
    let control = job.control();
    let mut backend = super::loopback();
    backend.connections[0].impulse = vec![-0.5];

    job.run(&mut backend).unwrap();
    let update = control.snapshot();

    assert!((update.playback.dbfs() + 12.).abs() < 0.01);
    assert!((update.inputs[0].peak.dbfs() + 18.0206).abs() < 0.01);
}

#[test]
fn last_sample_is_checked_before_rounding_and_unused_input_cannot_trigger_clip() {
    fn check<T: InputSample>(sample: T, silence: T, unused: T, expected: f32, hit: bool) {
        let mut request = settings();
        request.stream.rate_hz = 1_000;
        let job = SweepCapture::new(request);
        let control = job.control();
        assert_eq!(control.snapshot().inputs[0].full_scale_blocks, 0);
        let reader = control.clone();
        let mut backend = input(move |block, count| {
            let Progress::Recording { frames, total } = reader.progress() else {
                unreachable!()
            };
            let mut pcm = vec![silence; block.samples.len()];
            if frames + count == total {
                pcm[(count - 1) * 2..].copy_from_slice(&[unused, sample]);
            }
            block.copy_from(&pcm);
            Ok(count)
        });
        backend.fake.config.rate_hz = 1_000;
        backend.on_prepare = Box::new(|info| info.input.format = std::any::type_name::<T>().into());

        let recording = job.run(&mut backend).unwrap();
        let update = control.snapshot();

        assert_eq!(update.inputs.len(), 1);
        assert_eq!(update.inputs[0].peak.amplitude(), expected.abs());
        assert_eq!(update.inputs[0].full_scale_blocks, usize::from(hit));
        if expected.abs() < 1. {
            assert!(update.inputs[0].peak.dbfs() < 0.);
        }
        assert_eq!(recording.inputs()[0].reached_full_scale, hit);
        assert_eq!(*recording.inputs()[0].samples.last().unwrap(), expected);
    }

    for (sample, expected, hit) in [
        (i16::MIN, -1., true),
        (i16::MIN + 1, -32767. / 32768., false),
        (i16::MAX - 1, 32766. / 32768., false),
        (i16::MAX, 32767. / 32768., true),
    ] {
        check(sample, 0, i16::MAX, expected, hit);
        check((i32::from(sample) + 32768) as u16, 32768, 0, expected, hit);
    }
    for (sample, hit) in [
        (i32::MIN, true),
        (i32::MIN + 1, false),
        (i32::MAX - 1, false),
        (i32::MAX, true),
    ] {
        check(sample, 0, i32::MIN, sample.signum() as f32, hit);
    }
    for sign in [-1., 1.] {
        for (magnitude, hit) in [(1_f32.next_down(), false), (1., true), (1.25, true)] {
            let sample = sign * magnitude;
            check(sample, 0., 1., sample, hit);
        }
    }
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

    assert!(matches!(result, Err(super::CaptureError::Cancelled)));
    assert_eq!(update.progress, Progress::Cancelled);
    assert_eq!(update.inputs[0].full_scale_blocks, 1);
    assert_eq!(update.inputs[0].peak.amplitude(), 1.);
}
