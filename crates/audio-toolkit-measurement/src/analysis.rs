use std::sync::Arc;

use rustfft::{num_complex::Complex32, FftPlanner};
use thiserror::Error;

use crate::{Channel, Sweep, SweepRecording};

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

/// A channel's job in a particular analysis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelRole {
    Measurement,
    Reference,
}

/// Uncalibrated response relative to the generated sweep.
#[derive(Debug)]
pub struct Measurement {
    source: Arc<SweepRecording>,
    response_position: usize,
    pub impulse: Vec<ImpulsePoint>,
    pub magnitude: Vec<MagnitudePoint>,
}

impl Measurement {
    /// Sample with the greatest absolute amplitude, which may be a reflection.
    pub fn impulse_peak(&self) -> Option<&ImpulsePoint> {
        self.impulse.iter().max_by(|a, b| {
            a.relative_amplitude
                .abs()
                .total_cmp(&b.relative_amplitude.abs())
        })
    }

    /// The measurement channel supplies the recorded response. The reference
    /// channel is the output that carried the generated sweep.
    pub fn channel(&self, role: ChannelRole) -> &Channel {
        match role {
            ChannelRole::Measurement => &self.source.inputs()[self.response_position].channel,
            ChannelRole::Reference => &self.source.playback().output,
        }
    }

    pub fn source(&self) -> &Arc<SweepRecording> {
        &self.source
    }
}

#[derive(Debug, Error, PartialEq)]
pub enum AnalysisError {
    #[error("input channel {0} was not recorded")]
    MissingInput(u16),
    #[error("response contains non-finite samples")]
    NonFinite,
    #[error("response exceeded the recording tail, capture again with a longer tail")]
    Truncated,
    #[error("analysis needs a {required}-point FFT, exceeding the configured limit")]
    FftLimit { required: usize },
}

/// Use the generated sweep as the reference. Any recorded input can supply
/// the response, including an electrical loopback used to check the interface.
#[derive(Clone, Copy, Debug)]
pub struct SweepAnalysis {
    /// Device channel index, independent of recording order.
    pub response_input_index: u16,
    pub max_fft_points: usize,
}

impl SweepAnalysis {
    pub fn new(response_input_index: u16) -> Self {
        Self {
            response_input_index,
            max_fft_points: usize::MAX,
        }
    }

    /// Weak stimulus bins outside the sweep band can amplify hardware noise.
    /// The magnitude trace only covers the swept frequencies.
    pub fn analyze(&self, source: &Arc<SweepRecording>) -> Result<Measurement, AnalysisError> {
        let sweep = source.playback().sweep;
        let (response_position, input) = source
            .inputs()
            .iter()
            .enumerate()
            .find(|(_, input)| input.channel.index == self.response_input_index)
            .ok_or(AnalysisError::MissingInput(self.response_input_index))?;

        if input.truncated {
            return Err(AnalysisError::Truncated);
        }

        // Only delays through the end of the tail have a complete return.
        // Leave a full recording of padding beyond that interval so negative
        // time (e.g. sweep harmonics) cannot wrap into the displayed impulse.
        let tail_frames = sweep.tail_frames();
        let fft_len = (input.samples.len() + tail_frames).next_power_of_two();
        if fft_len > self.max_fft_points {
            return Err(AnalysisError::FftLimit { required: fft_len });
        }

        let mut planner = FftPlanner::new();
        let forward = planner.plan_fft_forward(fft_len);

        let spectrum = |samples: &[f32]| {
            let mut bins = vec![Complex32::default(); fft_len];
            for (bin, sample) in bins.iter_mut().zip(samples) {
                bin.re = *sample;
            }

            forward.process(&mut bins);
            bins
        };

        // Include identical lead-in and tail in both transforms so division
        // cancels the stimulus phase, leaving only the measurement path delay.
        let reference = spectrum(&source.playback().samples);
        let mut response = spectrum(&input.samples);

        // Suppress spectral nulls below -120 dB relative to the strongest bin.
        let peak_power = reference.iter().map(Complex32::norm_sqr).fold(0., f32::max);
        let power_floor = peak_power * 1e-12;

        for (bin, stimulus) in response.iter_mut().zip(reference) {
            let power = stimulus.norm_sqr();
            *bin = if power > power_floor {
                *bin * stimulus.conj() / power
            } else {
                Complex32::default()
            };

            if !bin.is_finite() {
                return Err(AnalysisError::NonFinite);
            }
        }

        let rate_hz = source.streams().input.rate_hz as f32;
        let magnitude = response[..=fft_len / 2]
            .iter()
            .enumerate()
            .filter_map(|(i, bin)| {
                let hz = i as f32 * rate_hz / fft_len as f32;
                (Sweep::START_HZ..=sweep.end_hz())
                    .contains(&f64::from(hz))
                    .then(|| MagnitudePoint {
                        hz,
                        relative_db: 20. * bin.norm().log10(),
                    })
            })
            .collect();

        planner.plan_fft_inverse(fft_len).process(&mut response);
        let impulse = response
            .into_iter()
            .take(tail_frames + 1)
            .enumerate()
            .map(|(i, bin)| ImpulsePoint {
                seconds: i as f32 / rate_hz,
                relative_amplitude: bin.re / fft_len as f32,
            })
            .collect();

        Ok(Measurement {
            source: Arc::clone(source),
            response_position,
            impulse,
            magnitude,
        })
    }
}
