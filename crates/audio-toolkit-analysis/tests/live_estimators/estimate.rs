use std::f64::consts::TAU;

use rustfft::{num_complex::Complex64, FftPlanner};

use super::live::Pair;

pub const ESTIMATORS: usize = 2;
pub const SUMMARIES: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bin {
    /// H1 and the mean of complex ratios.
    pub complex: [Complex64; ESTIMATORS],
    /// Mean dB, mean linear magnitude and RMS magnitude, reported in dB.
    pub summaries: [f64; SUMMARIES],
}

#[derive(Clone, Default)]
struct Sums {
    power: f64,
    cross: Complex64,
    ratios: Complex64,
    db: f64,
    magnitude: f64,
    squared: f64,
    count: usize,
}

pub fn db(magnitude: f64) -> f64 {
    20. * magnitude.log10()
}

impl Sums {
    fn add(&mut self, x: Complex64, y: Complex64) {
        let ratio = y / x;
        self.power += x.norm_sqr();
        self.cross += x.conj() * y;
        self.ratios += ratio;
        self.db += db(ratio.norm());
        self.magnitude += ratio.norm();
        self.squared += ratio.norm_sqr();
        self.count += 1;
    }

    fn finish(self) -> Option<Bin> {
        let n = self.count as f64;
        (self.count > 0).then(|| Bin {
            complex: [self.cross / self.power, self.ratios / n],
            summaries: [
                self.db / n,
                db(self.magnitude / n),
                db((self.squared / n).sqrt()),
            ],
        })
    }
}

pub fn analyze(
    pair: &Pair,
    end: usize,
    delay: usize,
    n: usize,
    count: usize,
    hop: usize,
) -> Vec<Option<Bin>> {
    let fft = FftPlanner::new().plan_fft_forward(n);
    let hann: Vec<_> = (0..n)
        .map(|i| 0.5 - 0.5 * (TAU * i as f64 / n as f64).cos())
        .collect();
    let spectrum = |samples: &[f32], stop| {
        let mut bins: Vec<_> = samples[stop - n..stop]
            .iter()
            .zip(&hann)
            .map(|(&s, w)| Complex64::from(f64::from(s) * w))
            .collect();
        fft.process(&mut bins);
        bins
    };

    let mut sums = vec![Sums::default(); n / 2 + 1];
    for age in (0..count).rev() {
        let stop = end - age * hop;
        let x = spectrum(&pair.reference, stop - delay);
        let y = spectrum(&pair.microphone, stop);
        let peak = x.iter().map(Complex64::norm_sqr).fold(0., f64::max);
        for (k, sum) in sums.iter_mut().enumerate() {
            if x[k].norm_sqr() > peak * 1e-5 {
                sum.add(x[k], y[k]);
            }
        }
    }
    sums.into_iter().map(Sums::finish).collect()
}
