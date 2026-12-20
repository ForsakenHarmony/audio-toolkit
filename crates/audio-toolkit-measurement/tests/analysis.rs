mod common;
use audio_toolkit_measurement::{AnalysisError, Capture, SweepAnalysis};
use common::{loopback, settings};
use std::sync::Arc;

#[test]
fn sweep_followed_by_its_inverse_recovers_a_unit_impulse() {
    let source = Capture::new(settings()).run(&mut loopback()).unwrap();
    let measurement = SweepAnalysis::new(1).analyze(&source).unwrap();
    assert!(Arc::ptr_eq(&source, measurement.source()));
    assert_eq!(measurement.impulse[0].seconds, 0.);
    assert!((measurement.impulse[0].relative_amplitude - 1.).abs() < 0.001);
    assert!(measurement.impulse[1..]
        .iter()
        .all(|p| p.relative_amplitude.abs() < 0.001));
    let magnitude = &measurement.magnitude;
    assert!((20. ..21.).contains(&magnitude.first().unwrap().hz));
    assert!((19_999. ..=20_000.).contains(&magnitude.last().unwrap().hz));
    assert!(magnitude.iter().all(|p| p.relative_db.abs() < 0.1));
}

fn check_db(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() <= 0.1,
        "got {actual} dB, expected {expected} dB"
    );
}

#[test]
fn delay_and_gain_are_relative_to_playback_for_different_lead_ins() {
    let mut fake = loopback();
    fake.connections[0].delay_frames = 513;
    fake.connections[0].impulse = vec![0.25];
    for lead_in in [0, 100, 481] {
        let mut request = settings();
        request.sweep.lead_in = std::time::Duration::from_millis(lead_in);
        let source = Capture::new(request.clone()).run(&mut fake).unwrap();
        let response = SweepAnalysis::new(1).analyze(&source).unwrap();
        let peak = response
            .impulse
            .iter()
            .max_by(|a, b| {
                a.relative_amplitude
                    .abs()
                    .total_cmp(&b.relative_amplitude.abs())
            })
            .unwrap();
        assert!((peak.seconds * 48_000. - 513.).abs() <= 1.);
        check_db(20. * peak.relative_amplitude.log10(), -12.0412);
        for hz in [100., 1000., 10_000.] {
            check_db(
                response
                    .magnitude
                    .iter()
                    .find(|p| (p.hz - hz).abs() < 0.1)
                    .unwrap()
                    .relative_db,
                -12.0412,
            );
        }
    }
}

#[test]
fn two_tap_response_is_repeatable_from_fixed_samples() {
    let mut fake = loopback();
    fake.connections[0].impulse = vec![0.5, 0.25];
    let source = Capture::new(settings()).run(&mut fake).unwrap();
    let first = SweepAnalysis::new(1).analyze(&source).unwrap();
    assert!((first.impulse[0].relative_amplitude - 0.5).abs() < 0.001);
    assert!((first.impulse[1].relative_amplitude - 0.25).abs() < 0.001);
    // At 12 kHz (one quarter of the sample rate), the taps are in quadrature.
    let point = first.magnitude.iter().find(|p| p.hz == 12_000.).unwrap();
    check_db(point.relative_db, -5.0515);
    let second = SweepAnalysis::new(1).analyze(&source).unwrap();
    assert_eq!(first.impulse, second.impulse);
    assert_eq!(first.magnitude, second.magnitude);
}

#[test]
fn silence_has_zero_amplitude_and_negative_infinite_decibels() {
    let mut fake = loopback();
    fake.connections[0].impulse.clear();
    let source = Capture::new(settings()).run(&mut fake).unwrap();
    let response = SweepAnalysis::new(1).analyze(&source).unwrap();
    assert!(response.impulse.iter().all(|p| p.relative_amplitude == 0.));
    assert!(response
        .magnitude
        .iter()
        .all(|p| p.relative_db == f32::NEG_INFINITY));
}

#[test]
fn retry_after_exceeding_the_fft_budget_keeps_the_same_samples_and_warning() {
    let source = {
        let mut fake = loopback();
        fake.connections[0].impulse = vec![40.];
        Capture::new(settings()).run(&mut fake).unwrap()
    };
    let original = source.inputs()[0].samples.clone();
    assert!(source.inputs()[0].clipped());
    assert!(matches!(
        SweepAnalysis {
            input_index: 1,
            max_fft_points: source.playback().len() / 2
        }
        .analyze(&source),
        Err(AnalysisError::FftLimit { .. })
    ));
    let measurement = SweepAnalysis::new(1).analyze(&source).unwrap();
    assert!(Arc::ptr_eq(&source, measurement.source()));
    assert_eq!(measurement.source().inputs()[0].samples, original);
    assert!(measurement.source().inputs()[0].clipped());
    check_db(measurement.magnitude[100].relative_db, 32.0412);
}

#[test]
fn the_default_tail_captures_a_14000_sample_delay_at_high_rates() {
    let mut fake = loopback();
    fake.config.rate_hz = 192_000;
    fake.connections[0].delay_frames = 14_000;
    let mut request = settings();
    request.stream.rate_hz = fake.config.rate_hz;
    let source = Capture::new(request.clone()).run(&mut fake).unwrap();
    let result = SweepAnalysis::new(1).analyze(&source).unwrap();
    check_db(20. * result.impulse[14_000].relative_amplitude.log10(), 0.);
    assert_eq!(result.impulse[14_000].seconds, 14_000. / 192_000.);
}

#[test]
fn the_last_tap_must_fit_in_the_tail() {
    let mut fake = loopback();
    fake.connections[0].impulse = vec![1., 0.125];
    fake.connections[0].delay_frames = 479;
    let mut request = settings();
    request.sweep.tail = std::time::Duration::from_millis(10);
    let source = Capture::new(request.clone()).run(&mut fake).unwrap();
    let result = SweepAnalysis::new(1).analyze(&source).unwrap();
    assert!((result.impulse[480].relative_amplitude - 0.125).abs() < 0.001);
    fake.connections[0].delay_frames += 1;
    let truncated = Capture::new(request.clone()).run(&mut fake).unwrap();
    assert!(matches!(
        SweepAnalysis::new(1).analyze(&truncated),
        Err(AnalysisError::Truncated)
    ));
    assert_eq!(
        truncated.inputs()[0].samples.len(),
        source.inputs()[0].samples.len()
    );
}
