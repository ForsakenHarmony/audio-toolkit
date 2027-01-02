use std::f64::consts::TAU;

use rustfft::{num_complex::Complex64, FftPlanner};

use super::{estimate::*, live::Pair, COUNT, HOP, LONG, MS, RATE, SHORT};

const MAGNITUDES: usize = ESTIMATORS + SUMMARIES;

#[derive(Default)]
pub struct Errors {
    /// H1, mean complex ratio, mean dB, mean linear magnitude and RMS magnitude.
    pub magnitude: [f64; MAGNITUDES],
    pub phase: [f64; ESTIMATORS],
    pub bias: [f64; ESTIMATORS],
}

pub struct Report {
    pub bands: [Errors; 3],
    pub peaks: [usize; ESTIMATORS],
}

fn errors(bins: &[Option<Bin>], hz: std::ops::Range<usize>, residual: usize, echo: f32) -> Errors {
    let n = 2 * (bins.len() - 1);
    let mut sums = Errors::default();
    let mut count = 0.;
    for (k, bin) in bins.iter().enumerate() {
        if !hz.contains(&(k * RATE / n)) {
            continue;
        }
        let bin = bin.expect("broadband excitation");
        let omega = TAU * k as f64 / n as f64;
        let expected = Complex64::from_polar(0.5, -omega * residual as f64)
            * (1. + Complex64::from_polar(f64::from(echo), -omega * MS as f64));

        for (i, h) in bin.complex.into_iter().enumerate() {
            let ratio = h / expected;
            sums.bias[i] += db(ratio.norm());
            sums.magnitude[i] += db(ratio.norm()).powi(2);
            sums.phase[i] += ratio.arg().to_degrees().powi(2);
        }
        for (i, value) in bin.summaries.into_iter().enumerate() {
            sums.magnitude[ESTIMATORS + i] += (value - db(expected.norm())).powi(2);
        }
        count += 1.;
    }
    let rms = |sum: f64| (sum / count).sqrt();
    Errors {
        magnitude: sums.magnitude.map(rms),
        phase: sums.phase.map(rms),
        bias: sums.bias.map(|s| s / count),
    }
}

pub fn impulse_peaks(bins: &[Option<Bin>]) -> Option<[(usize, f64); ESTIMATORS]> {
    if bins.iter().all(Option::is_none) {
        return None;
    }
    let inverse = FftPlanner::new().plan_fft_inverse(LONG);
    Some(std::array::from_fn(|i| {
        let mut spectrum: Vec<_> = (0..LONG)
            .map(|k| {
                let h = bins[k.min(LONG - k)].map_or(Complex64::default(), |bin| bin.complex[i]);
                if k > LONG / 2 {
                    h.conj()
                } else {
                    h
                }
            })
            .collect();
        inverse.process(&mut spectrum);
        let frame = (0..LONG)
            .max_by(|&a, &b| spectrum[a].re.abs().total_cmp(&spectrum[b].re.abs()))
            .unwrap();
        (frame, spectrum[frame].re / LONG as f64)
    }))
}

/// Keep the shortest aligned span that includes the delayed reference.
pub fn replay(pair: &Pair, end: usize, delay: usize, n: usize) -> Vec<Option<Bin>> {
    let original = analyze(pair, end, delay, n, COUNT, HOP);
    let span = n + (COUNT - 1) * HOP + delay;
    let retained = Pair {
        reference: pair.reference[end - span..end].to_vec(),
        microphone: pair.microphone[end - span..end].to_vec(),
    };
    let offline = analyze(&retained, span, delay, n, COUNT, HOP);
    assert_eq!(original, offline);
    offline
}

fn bands(
    pair: &Pair,
    end: usize,
    delay: usize,
    residual: usize,
    echo: f32,
) -> ([Errors; 3], Vec<Option<Bin>>) {
    let long = replay(pair, end, delay, LONG);
    let short = replay(pair, end, delay, SHORT);
    let bands = [
        errors(&long, 100..20000, residual, echo),
        errors(&long, 100..3000, residual, echo),
        errors(&short, 3000..20000, residual, echo),
    ];
    (bands, long)
}

pub fn report(
    label: &str,
    pair: &Pair,
    end: usize,
    delay: usize,
    residual: usize,
    echo: f32,
) -> Report {
    let (bands, long) = bands(pair, end, delay, residual, echo);
    let peaks = impulse_peaks(&long).unwrap().map(|(frame, _)| frame);
    println!("{label} echo {echo}, peaks {peaks:?}");
    for (name, b) in ["fixed", "low", "high"].into_iter().zip(&bands) {
        println!(
            "{name}: RMS dB {:.3?}, RMS deg {:.3?}, bias dB {:.3?}",
            b.magnitude, b.phase, b.bias
        );
    }
    Report { bands, peaks }
}

pub fn settling(pair: &Pair, step: usize) -> [[usize; MAGNITUDES]; 3] {
    let mut settled = [[0; MAGNITUDES]; 3];
    for (hop, end) in (step..=pair.microphone.len()).step_by(HOP).enumerate() {
        let (responses, _) = bands(pair, end, MS, 0, 0.);
        for (times, b) in settled.iter_mut().zip(responses) {
            for (time, error) in times.iter_mut().zip(b.magnitude) {
                if error > 0.25 {
                    *time = hop + 1;
                }
            }
        }
    }
    settled
}
