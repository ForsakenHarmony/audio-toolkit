//! Reproduce docs/live-transfer-estimators.md with --test live_estimators -- --nocapture.

#[path = "live_estimators/estimate.rs"]
mod estimate;
#[path = "../../audio-toolkit-measurement/tests/common/live.rs"]
mod live;
#[path = "live_estimators/report.rs"]
mod report;

use estimate::analyze;
use live::{noise, record, RATE, SEED};
use report::report;

const LONG: usize = 4096;
const SHORT: usize = 512;
const HOP: usize = 512;
const COUNT: usize = 16;
const END: usize = 32768;
const MS: usize = RATE / 1000;

#[test]
fn opposite_polarities_cancel_only_in_the_complex_estimates() {
    for n in [LONG, SHORT] {
        let block: Vec<_> = noise(SEED).take(n).map(|x| x * 0.25).collect();
        let pair = record(
            block.repeat(2),
            &[(0, 1.)],
            |i| if i < n { 0.5 } else { -0.5 },
            0.,
            0.,
        );

        let spectrum = analyze(&pair, 2 * n, 0, n, 2, n);
        let bin = spectrum[n * 1500 / RATE].unwrap();

        println!("{n} opposite: {bin:?}");
        for h in bin.complex {
            assert!(h.norm() < 1e-12);
        }
        for db in bin.summaries {
            assert!((db + 6.0206).abs() < 1e-4);
        }
    }
}

#[test]
fn aligned_gain_and_delayed_reflection_match_the_known_path() {
    for echo in [0., 0.25] {
        let feed = noise(SEED).take(END).map(|x| x * 0.25).collect();
        let pair = record(feed, &[(MS, 1.), (2 * MS, echo)], |_| 0.5, 0., 0.);

        let result = report("aligned", &pair, END, MS, 0, echo);

        assert_eq!(result.peaks, [0, 0]);
        if echo == 0. {
            for n in [LONG, SHORT] {
                for bin in analyze(&pair, END, MS, n, COUNT, HOP) {
                    assert!(bin
                        .unwrap()
                        .complex
                        .iter()
                        .all(|h| (h - 0.5).norm() < 1e-10));
                }
            }
        }
        for (i, band) in result.bands.iter().enumerate() {
            let (db, degrees) = match (echo == 0., i) {
                (true, _) => (1e-8, 1e-8),
                (_, 2) => (0.2, 1.2),
                _ => (0.03, 0.2),
            };
            assert!(band.magnitude[0] < db && band.phase[0] < degrees);
            assert!(band.magnitude.iter().all(|&d| d < 0.6));
            assert!(band.phase.iter().all(|&p| p < 3.));
        }
    }
}

#[test]
fn noise_on_the_microphone_and_reference_have_different_effects() {
    for (name, x, y) in [
        ("level", 0., 0.),
        ("mic", 0., 0.0125),
        ("reference", 0.125, 0.),
    ] {
        let feed = noise(SEED)
            .take(END)
            .enumerate()
            .map(|(i, v)| v * if i / 2048 % 2 == 0 { 0.25 } else { 0.025 })
            .collect();
        let pair = record(feed, &[(MS, 1.)], |_| 0.5, x, y);

        let result = report(name, &pair, END, MS, 0, 0.);

        assert_eq!(result.peaks, [0, 0]);
        for b in result.bands {
            match name {
                "level" => assert!(b.magnitude.iter().all(|&d| d < 1e-8)),
                "mic" => {
                    assert!(b.magnitude[0] < 0.55 && b.phase[0] < 3.5);
                    assert!(b.magnitude[0] < b.magnitude[1] && b.phase[0] < b.phase[1]);
                }
                _ => assert!(b.bias[0] < -1.),
            }
        }
    }
}

#[test]
fn a_large_residual_delay_disrupts_short_windows() {
    let feed = noise(SEED).take(END).map(|x| x * 0.25).collect();
    let pair = record(feed, &[(5 * MS, 1.)], |_| 0.5, 0., 0.);

    for delay in [0, MS, 5 * MS] {
        let residual = 5 * MS - delay;
        let result = report("delayed", &pair, END, delay, residual, 0.);

        assert_eq!(result.peaks, [residual; 2]);
        let [fixed, _, high] = result.bands;
        if residual == 0 {
            assert!(high.magnitude.iter().all(|&d| d < 1e-8));
        } else {
            assert!(fixed.magnitude[0] < 0.5 && high.magnitude[0] > 4.);
            assert!(fixed.phase.iter().all(|&p| p < 8.));
            assert!(high.phase.iter().all(|&p| p > 25.));
        }
    }
}

#[test]
fn silent_and_weak_bands_leave_gaps_even_with_microphone_noise() {
    use std::f64::consts::TAU;

    let feed = (0..END)
        .map(|i| {
            let tone = |hz: f64| (TAU * hz * i as f64 / RATE as f64).sin();
            (0.25 * (tone(750.) + tone(6000.)) + 0.00025 * tone(12000.)) as f32
        })
        .collect();
    let pair = record(feed, &[(MS, 1.)], |_| 0.5, 0., 0.0125);

    for n in [LONG, SHORT] {
        let bins = report::replay(&pair, END, MS, n);
        let valid = bins.iter().filter(|b| b.is_some()).count();
        println!("{n}: {valid}/{} bins usable", bins.len());

        assert_eq!(valid, 6);
        for hz in [750, 6000] {
            let center = hz * n / RATE;
            assert!(bins[center - 1..=center + 1].iter().all(Option::is_some));
            let bin = bins[center].unwrap();
            assert!(bin.complex.iter().all(|h| (h.norm() - 0.5).abs() < 0.01));
        }
        for hz in [1500, 12000] {
            assert!(bins[hz * n / RATE].is_none());
        }
    }
}

#[test]
fn gain_step_settles_within_the_history_span() {
    let step = END / 2;
    for after in [0.25, 0.025] {
        let feed = noise(SEED)
            .take(END)
            .enumerate()
            .map(|(i, v)| v * if i + MS < step { 0.25 } else { after })
            .collect();
        let pair = record(
            feed,
            &[(MS, 1.)],
            |i| if i < step { 0.25 } else { 0.5 },
            0.,
            0.,
        );

        let hops = report::settling(&pair, step);

        println!("reference {after}: {hops:?} hops");
        for (band, times) in hops.iter().enumerate() {
            let expected = if band == 2 {
                16
            } else if after == 0.25 {
                20
            } else {
                22
            };
            assert!(times[0].abs_diff(expected) <= 1);
            let limit = if band == 2 {
                COUNT
            } else {
                COUNT - 1 + LONG / HOP
            };
            assert!(times.iter().all(|&t| (1..=limit).contains(&t)));
        }
    }
}

#[test]
fn retained_inputs_support_switching_estimators_mid_average() {
    // The first observation has four times the reference power and half the gain.
    for n in [LONG, SHORT] {
        let block: Vec<_> = noise(SEED).take(n).map(|x| x * 0.125).collect();
        let feed = block
            .iter()
            .map(|x| x * 2.)
            .chain(block.iter().copied())
            .collect();
        let saved = record(feed, &[(0, 1.)], |i| if i < n { 0.25 } else { 0.5 }, 0., 0.);

        let select = |method: usize| {
            let bin = analyze(&saved, 2 * n, 0, n, 2, n)[n * 1500 / RATE].unwrap();
            (bin.complex[method], bin.summaries)
        };
        let h1 = select(0);
        let ratios = select(1);

        println!("{n} power change: {h1:?}, {ratios:?}");
        assert!((h1.0 - 0.3).norm() < 1e-12);
        assert!((ratios.0 - 0.375).norm() < 1e-12);
        assert_eq!(h1.1, ratios.1);
        for (value, target) in h1.1.into_iter().zip([-9.0309, -8.5194, -8.0618]) {
            assert!((value - target).abs() < 1e-4);
        }
        assert_eq!(select(0), h1);
    }
}

#[test]
fn band_limited_impulse_uses_only_excited_frequencies() {
    let mut feed: Vec<_> = noise(SEED).take(END).map(|x| x * 0.25).collect();
    for _ in 0..8 {
        for i in (1..END).rev() {
            feed[i] = (feed[i] + feed[i - 1]) * 0.5;
        }
    }
    let pair = record(feed, &[(MS, 1.)], |_| 0.5, 0., 0.);

    let bins = report::replay(&pair, END, MS, LONG);
    let peaks = report::impulse_peaks(&bins).unwrap();

    let valid = bins.iter().flatten().count();
    println!("{valid} usable bins, peaks {peaks:?}");
    assert_eq!(valid, 1347);
    // Independent Fourier sums for seed 42 give these positive bins and DC.
    for (k, bin) in bins.iter().enumerate() {
        let excited = matches!(
            k,
            0..=1279 | 1281..=1315 | 1317..=1323 | 1325..=1328 | 1330..=1338
                | 1343..=1346 | 1348 | 1352..=1353 | 1360 | 1363..=1365 | 1394
        );
        assert_eq!(bin.is_some(), excited, "bin {k}");
    }

    // Each positive frequency also has a negative counterpart. DC occurs once.
    let expected = 0.5 * 2693. / LONG as f64;
    for (frame, amplitude) in peaks {
        assert_eq!(frame, 0);
        assert!((amplitude - expected).abs() < 1e-10);
    }
    let silent = record(vec![0.; END], &[(MS, 1.)], |_| 0.5, 0., 0.0125);
    let gaps = report::replay(&silent, END, MS, LONG);
    assert!(report::impulse_peaks(&gaps).is_none());
}
