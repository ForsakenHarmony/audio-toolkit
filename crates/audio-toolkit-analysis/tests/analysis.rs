mod common;
#[path = "common/rates.rs"]
mod rates;

use std::sync::Arc;

use audio_toolkit_analysis::{AnalysisError, SweepAnalysis, TransferEstimate, TransferPoint};
use audio_toolkit_measurement::SweepCapture;
use common::{loopback, settings};
use rates::{settings_at_rate, RATES};

#[test]
fn loopback_recovers_a_band_limited_unit_impulse() {
    for rate in RATES {
        let mut fake = loopback();
        let request = settings_at_rate(&mut fake, rate);
        let source = SweepCapture::new(request).run(&mut fake).unwrap();

        let measurement = SweepAnalysis::new(1).analyze(&source).unwrap();

        assert!(Arc::ptr_eq(&source, measurement.source()));
        let peak = measurement.impulse_peak().unwrap();
        assert_eq!(peak.seconds, 0.);
        assert!((peak.relative_amplitude - 1.).abs() < 0.001);

        // A band-limited pulse spreads over adjacent frames. Bound its
        // sidelobes after 1 ms to -52 dB relative to the unit peak.
        let sidelobe = measurement
            .impulse()
            .iter()
            .filter(|p| p.seconds >= 0.001)
            .map(|p| p.relative_amplitude.abs())
            .fold(0., f32::max);
        eprintln!("{rate} Hz, largest sidelobe after 1 ms {sidelobe:.6}");
        assert!(sidelobe < 0.0025);

        let transfer = measurement.transfer_function();
        let end = source.playback().sweep.end_hz() as f32;
        assert!((20.0..21.0).contains(&transfer.first().unwrap().hz));
        assert!((end - 1.0..=end).contains(&transfer.last().unwrap().hz));
        // Include both tapered edges. A unit path must stay flat with zero phase.
        for point in transfer {
            assert!(magnitude_db(point).abs() < 0.1);
            assert!(point.phase_radians().unwrap().abs() < 1e-5);
        }
    }
}

fn magnitude_db(point: &TransferPoint) -> f32 {
    point
        .magnitude_db()
        .unwrap_or_else(|| panic!("missing magnitude at {} Hz", point.hz))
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

    for rate in RATES {
        for lead_in in [0, 481] {
            let mut request = settings_at_rate(&mut fake, rate);
            request.sweep.lead_in = std::time::Duration::from_millis(lead_in);

            let source = SweepCapture::new(request).run(&mut fake).unwrap();
            let response = SweepAnalysis::new(1).analyze(&source).unwrap();

            let peak = response.impulse_peak().unwrap();
            assert!((peak.seconds * rate as f32 - 513.).abs() <= 1.);
            check_db(20. * peak.relative_amplitude.log10(), -12.0412);

            for hz in [100., 1000., 10_000.] {
                let point = response
                    .transfer_function()
                    .iter()
                    .find(|point| (point.hz - hz).abs() < 0.1)
                    .unwrap();

                check_db(magnitude_db(point), -12.0412);

                let phase = -std::f64::consts::TAU * f64::from(point.hz) * 513. / f64::from(rate);
                let error = f64::from(point.phase_radians().unwrap()) - phase;
                assert!(error.sin().atan2(error.cos()).abs() < 0.001);
            }
        }
    }
}

#[test]
fn two_tap_response_is_repeatable_from_fixed_samples() {
    let mut fake = loopback();
    let unit = SweepCapture::new(settings()).run(&mut fake).unwrap();
    let pulse = SweepAnalysis::new(1).analyze(&unit).unwrap();
    let adjacent = pulse.impulse()[1].relative_amplitude;

    fake.connections[0].impulse = vec![0.5, 0.25];

    let source = SweepCapture::new(settings()).run(&mut fake).unwrap();
    let first = SweepAnalysis::new(1).analyze(&source).unwrap();

    // Each tap contributes its symmetric pulse to the adjacent sample.
    assert!((first.impulse()[0].relative_amplitude - (0.5 + 0.25 * adjacent)).abs() < 0.001);
    assert!((first.impulse()[1].relative_amplitude - (0.25 + 0.5 * adjacent)).abs() < 0.001);

    // At 12 kHz (one quarter of the sample rate), the taps are in quadrature.
    let point = first
        .transfer_function()
        .iter()
        .find(|p| p.hz == 12_000.)
        .unwrap();
    let TransferEstimate::Measured(ratio) = point.estimate else {
        panic!("12 kHz must be excited");
    };
    assert!((ratio.re - 0.5).abs() < 1e-5);
    assert!((ratio.im + 0.25).abs() < 1e-5);
    check_db(magnitude_db(point), -5.0515);
    assert!((point.phase_radians().unwrap() + 0.463648).abs() < 1e-5);

    let second = SweepAnalysis::new(1).analyze(&source).unwrap();
    assert_eq!(first.impulse(), second.impulse());
    assert_eq!(first.transfer_function(), second.transfer_function());
}

#[test]
fn silence_has_zero_amplitude_and_negative_infinite_decibels() {
    let mut fake = loopback();
    fake.connections[0].impulse.clear();

    let source = SweepCapture::new(settings()).run(&mut fake).unwrap();
    let response = SweepAnalysis::new(1).analyze(&source).unwrap();

    assert!(!response.impulse().is_empty());
    assert!(response
        .impulse()
        .iter()
        .all(|p| p.relative_amplitude == 0.));
    assert!(response
        .transfer_function()
        .iter()
        .all(|p| p.magnitude_db() == Some(f32::NEG_INFINITY) && p.phase_radians().is_none()));
}

#[test]
fn retry_after_exceeding_the_fft_budget_keeps_the_same_samples_and_warning() {
    let source = {
        let mut fake = loopback();
        fake.connections[0].impulse = vec![40.];
        SweepCapture::new(settings()).run(&mut fake).unwrap()
    };

    let original = source.inputs()[0].samples.clone();
    assert!(source.inputs()[0].reached_full_scale);

    assert!(matches!(
        SweepAnalysis {
            response_input_index: 1,
            max_fft_points: source.playback().samples.len() / 2
        }
        .analyze(&source),
        Err(AnalysisError::FftLimit { .. })
    ));

    let measurement = SweepAnalysis::new(1).analyze(&source).unwrap();

    assert!(Arc::ptr_eq(&source, measurement.source()));
    assert_eq!(measurement.source().inputs()[0].samples, original);
    assert!(measurement.source().inputs()[0].reached_full_scale);
    check_db(magnitude_db(&measurement.transfer_function()[100]), 32.0412);
}

#[test]
fn the_default_tail_captures_a_14000_sample_delay_at_high_rates() {
    let mut fake = loopback();
    fake.config.rate_hz = 192_000;
    fake.connections[0].delay_frames = 14_000;

    let mut request = settings();
    request.stream.rate_hz = fake.config.rate_hz;

    let source = SweepCapture::new(request.clone()).run(&mut fake).unwrap();
    let result = SweepAnalysis::new(1).analyze(&source).unwrap();

    check_db(
        20. * result.impulse()[14_000].relative_amplitude.log10(),
        0.,
    );
    assert_eq!(result.impulse()[14_000].seconds, 14_000. / 192_000.);
}

#[test]
fn the_last_tap_must_fit_in_the_tail() {
    let mut fake = loopback();
    fake.connections[0].impulse = vec![0., 0.125];
    fake.connections[0].delay_frames = 479;

    let mut request = settings();
    request.sweep.tail = std::time::Duration::from_millis(10);

    let source = SweepCapture::new(request.clone()).run(&mut fake).unwrap();
    let result = SweepAnalysis::new(1).analyze(&source).unwrap();

    assert!((result.impulse()[480].relative_amplitude - 0.125).abs() < 0.001);

    fake.connections[0].impulse = vec![0., 40.];
    fake.connections[0].delay_frames += 1;
    let truncated = SweepCapture::new(request).run(&mut fake).unwrap();

    let original = truncated.inputs()[0].samples.clone();

    for _ in 0..2 {
        assert!(matches!(
            SweepAnalysis::new(1).analyze(&truncated),
            Err(AnalysisError::Truncated)
        ));
        assert_eq!(truncated.inputs()[0].samples, original);
        assert!(truncated.inputs()[0].truncated);
        assert!(truncated.inputs()[0].reached_full_scale);
    }
    assert_eq!(
        truncated.inputs()[0].samples.len(),
        source.inputs()[0].samples.len()
    );
}
