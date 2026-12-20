use std::sync::Arc;

use rustfft::{num_complex::Complex32, FftPlanner};
use thiserror::Error;

use crate::{Recording, Sweep};

#[derive(Debug, PartialEq)]
pub struct ImpulsePoint {
    pub seconds: f32,
    pub relative_amplitude: f32,
}

#[derive(Debug, PartialEq)]
pub struct MagnitudePoint {
    pub hz: f32,
    /// Relative to the digital stimulus. Silence is negative infinity.
    pub relative_db: f32,
}

/// Uncalibrated response relative to the generated sweep.
#[derive(Debug)]
pub struct Measurement {
    source: Arc<Recording>,
    pub impulse: Vec<ImpulsePoint>,
    pub magnitude: Vec<MagnitudePoint>,
}

impl Measurement {
    pub fn source(&self) -> &Arc<Recording> {
        &self.source
    }
}

#[derive(Debug, Error, PartialEq)]
pub enum AnalysisError {
    #[error("response contains non-finite samples")]
    NonFinite,
    #[error("analysis needs a {required}-point FFT, exceeding the configured limit")]
    FftLimit { required: usize },
}

impl Recording {
    pub fn analyze(self: &Arc<Self>) -> Result<Measurement, AnalysisError> {
        self.analyze_with_fft_limit(usize::MAX)
    }

    /// Bound transform storage before allocating either spectrum.
    pub fn analyze_with_fft_limit(
        self: &Arc<Self>,
        max_points: usize,
    ) -> Result<Measurement, AnalysisError> {
        let n = self.samples().len().next_power_of_two();
        if n > max_points {
            return Err(AnalysisError::FftLimit { required: n });
        }
        let mut planner = FftPlanner::new();
        let forward = planner.plan_fft_forward(n);
        let spectrum = |samples: &[f32]| {
            let mut bins = vec![Complex32::default(); n];
            for (bin, sample) in bins.iter_mut().zip(samples) {
                bin.re = *sample;
            }
            forward.process(&mut bins);
            bins
        };

        // Include identical lead-in and tail in both transforms so division
        // cancels the stimulus phase, leaving only the measurement path delay.
        let reference = spectrum(self.sweep().samples());
        let mut response = spectrum(self.samples());
        let peak = reference.iter().map(Complex32::norm_sqr).fold(0., f32::max);
        for (bin, stimulus) in response.iter_mut().zip(reference) {
            // Suppress spectral nulls below -120 dB relative to the strongest bin.
            let power = stimulus.norm_sqr();
            *bin = if power > peak * 1e-12 {
                *bin * stimulus.conj() / power
            } else {
                Complex32::default()
            };
            if !bin.is_finite() {
                return Err(AnalysisError::NonFinite);
            }
        }

        let rate = self.streams().input.rate_hz as f32;
        let magnitude = response[..=n / 2]
            .iter()
            .enumerate()
            .filter_map(|(i, bin)| {
                let hz = i as f32 * rate / n as f32;
                (Sweep::START_HZ..=self.sweep().end_hz())
                    .contains(&f64::from(hz))
                    .then(|| MagnitudePoint {
                        hz,
                        relative_db: 20. * bin.norm().log10(),
                    })
            })
            .collect();

        planner.plan_fft_inverse(n).process(&mut response);
        let impulse = response
            .into_iter()
            .take(self.samples().len())
            .enumerate()
            .map(|(i, bin)| ImpulsePoint {
                seconds: i as f32 / rate,
                relative_amplitude: bin.re / n as f32,
            })
            .collect();
        Ok(Measurement {
            source: Arc::clone(self),
            impulse,
            magnitude,
        })
    }
}
