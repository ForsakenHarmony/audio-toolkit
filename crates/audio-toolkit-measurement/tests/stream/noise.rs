use std::f32::consts::{PI, TAU};

use audio_toolkit_measurement::{Measurement, SweepAnalysis, SweepCapture};

use super::{input, settings};

const RATES: [u32; 4] = [44_100, 48_000, 96_000, 192_000];
const DELAY: usize = 513;
const ECHO: usize = 2048;

fn noisy_response(rate: u32, noise_peak: f32, connected: bool) -> Measurement {
    // Same sequence on every run, independent of block boundaries.
    let mut state = 42_u32;
    let mut backend = input(move |block, frames| {
        for sample in block.samples.iter_mut().skip(1).step_by(2) {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            *sample += noise_peak * (state as i32 as f32 / 2_147_483_648.);
        }
        block.check_float_samples();
        Ok(frames)
    });

    let mut request = settings();
    request.stream.rate_hz = rate;
    backend.fake.config.rate_hz = rate;
    let cables = &mut backend.fake.connections;
    if connected {
        // Three-tap low-pass with DC gain 0.5 and a quarter-strength reflection.
        cables[0].delay_frames = DELAY - 1;
        cables[0].impulse = vec![0.125, 0.25, 0.125];
        let mut echo = cables[0].clone();
        echo.delay_frames += ECHO;
        for tap in &mut echo.impulse {
            *tap *= 0.25;
        }
        cables.push(echo);
    } else {
        cables.clear();
    }

    let source = SweepCapture::new(request).run(&mut backend).unwrap();
    SweepAnalysis::new(1).analyze(&source).unwrap()
}

fn rms_magnitude_error_db(result: &Measurement, rate: u32) -> f32 {
    let mut sum = 0.;
    let mut count = 0;
    for point in &result.magnitude {
        if (100.0..=10_000.0).contains(&point.hz) {
            let cycles = point.hz / rate as f32;
            let direct = 0.5 * (PI * cycles).cos().powi(2);
            // Magnitude of 1 + 0.25 exp(-j 2π f Δt).
            let reflected = (1.0625 + 0.5 * (TAU * cycles * ECHO as f32).cos()).sqrt();
            let error = point.relative_db - 20. * (direct * reflected).log10();
            sum += error.powi(2);
            count += 1;
        }
    }
    (sum / count as f32).sqrt()
}

#[test]
fn noise_does_not_mask_the_direct_arrival_or_create_late_reflections() {
    for rate in RATES {
        for (noise, limit) in [(0.00001, 0.01), (0.0001, 0.1), (0.003, 2.)] {
            let result = noisy_response(rate, noise, true);
            let peak = result.impulse_peak().unwrap();
            let frame = peak.seconds * rate as f32;
            let reflection = result.impulse[DELAY + ECHO].relative_amplitude;
            let guard = rate as usize / 1000;
            let spurious = result
                .impulse
                .iter()
                .enumerate()
                .filter(|(i, _)| i.abs_diff(DELAY) > guard && i.abs_diff(DELAY + ECHO) > guard)
                .map(|(_, p)| p.relative_amplitude.abs())
                .fold(0., f32::max);
            let error = rms_magnitude_error_db(&result, rate);

            eprintln!(
                "{rate} Hz, noise {noise}, peak frame {frame:.2}, false arrival {spurious:.6}, RMS error {error:.6} dB"
            );
            assert!((frame - DELAY as f32).abs() <= 1.);
            assert!((reflection / peak.relative_amplitude - 0.25).abs() < 0.01);
            assert!(spurious < 0.002);
            assert!(error < limit);
        }
    }
}

#[test]
fn quiet_disconnected_input_has_no_large_arrival() {
    for rate in RATES {
        let result = noisy_response(rate, 0.0001, false);
        let largest = result.impulse_peak().unwrap().relative_amplitude.abs();
        eprintln!("{rate} disconnected {largest:.6}");
        assert!(largest < 0.0001);
    }
}
