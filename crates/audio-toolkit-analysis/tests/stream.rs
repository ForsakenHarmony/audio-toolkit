mod common;
#[path = "stream/noise.rs"]
mod noise;
#[path = "common/rates.rs"]
mod rates;

#[path = "../../audio-toolkit-measurement/tests/common/input.rs"]
mod adapter;

use std::time::Duration;

use adapter::input;
use audio_toolkit_analysis::{AnalysisError, SweepAnalysis};
use audio_toolkit_measurement::SweepCapture;
use common::settings;

#[test]
fn distortion_does_not_wrap_into_a_late_reflection() {
    let mut request = settings();
    request.sweep.tail = Duration::from_millis(250);

    let mut nonlinear = input(|block, frames| {
        // Add a second harmonic at one percent of the stimulus amplitude.
        let amplitude = 0.03162278;
        for x in block.samples.iter_mut() {
            if *x != 0. {
                *x += 0.01 * amplitude * (1. - 2. * (*x / amplitude).powi(2));
            }
        }

        block.check_float_samples();
        Ok(frames)
    });

    let source = SweepCapture::new(request).run(&mut nonlinear).unwrap();
    let result = SweepAnalysis::new(1).analyze(&source).unwrap();

    let late = result
        .impulse()
        .iter()
        .filter(|p| p.seconds > 0.01)
        .map(|p| p.relative_amplitude.abs())
        .fold(0., f32::max);
    assert!(late < 0.001, "unexpected late peak {late}");

    let sweep = source.playback().sweep;
    assert_eq!(result.impulse().len(), sweep.tail_frames() + 1);
}

#[test]
fn non_finite_input_survives_failed_analysis() {
    let mut invalid = input(|block, frames| {
        block.samples[1] = f32::NAN;
        block.check_float_samples();
        Ok(frames)
    });

    let source = SweepCapture::new(settings()).run(&mut invalid).unwrap();

    assert!(matches!(
        SweepAnalysis::new(1).analyze(&source),
        Err(AnalysisError::NonFinite)
    ));
    assert!(source.inputs()[0].samples[0].is_nan());
}

#[test]
fn samples_at_the_end_cannot_establish_truncation_without_backend_evidence() {
    // This wrapper, like hardware, has no way to report pending acoustic arrivals.
    let mut backend = input(|_, frames| Ok(frames));
    backend.fake.connections[0].delay_frames = 481;
    let mut request = settings();
    request.sweep.tail = Duration::from_millis(10);

    let recording = SweepCapture::new(request).run(&mut backend).unwrap();

    let input = &recording.inputs()[0];
    assert_ne!(*input.samples.last().unwrap(), 0.);
    assert!(!input.truncated);

    let result = SweepAnalysis::new(1).analyze(&recording).unwrap();

    // The true unit peak lies one frame beyond the reported interval.
    let peak = result.impulse_peak().unwrap();
    assert!(peak.seconds <= 0.010);
    assert!(peak.relative_amplitude.abs() < 0.5);
}
