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

    /// Both traces use only swept frequencies. The impulse is band-limited
    /// and normalized to recover the gain of an isolated, sample-aligned path.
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

        if input.samples.iter().any(|sample| !sample.is_finite()) {
            return Err(AnalysisError::NonFinite);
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

        let rate_hz = source.streams().input.rate_hz as f32;
        let (magnitude, impulse_scale) = deconvolve(sweep, reference, &mut response)?;

        planner.plan_fft_inverse(fft_len).process(&mut response);
        let impulse = response
            .into_iter()
            .take(tail_frames + 1)
            .enumerate()
            .map(|(i, bin)| ImpulsePoint {
                seconds: i as f32 / rate_hz,
                relative_amplitude: bin.re / impulse_scale,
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

fn deconvolve(
    sweep: Sweep,
    reference: Vec<Complex32>,
    response: &mut [Complex32],
) -> Result<(Vec<MagnitudePoint>, f32), AnalysisError> {
    let fft_len = response.len();
    let bin_hz = sweep.rate_hz() as f32 / fft_len as f32;
    let start = Sweep::START_HZ as f32;
    let end = sweep.end_hz() as f32;
    let peak_power = reference.iter().map(Complex32::norm_sqr).fold(0., f32::max);
    // Limit inverse gain at weak bins without biasing stronger bins.
    // The floor is -50 dB relative to the strongest stimulus bin.
    let power_floor = peak_power * 1e-5;
    let mut magnitude = Vec::new();
    let mut weight_sum = 0_f64;

    for (i, (bin, stimulus)) in response.iter_mut().zip(reference).enumerate() {
        // Reject both halves of the spectrum outside the swept band.
        let hz = i.min(fft_len - i) as f32 * bin_hz;
        if !(start..=end).contains(&hz) {
            *bin = Complex32::default();
            continue;
        }

        let power = stimulus.norm_sqr();
        let denominator = power.max(power_floor);
        *bin = *bin * stimulus.conj() / denominator;
        if !bin.is_finite() {
            return Err(AnalysisError::NonFinite);
        }

        if i <= fft_len / 2 {
            magnitude.push(MagnitudePoint {
                hz,
                relative_db: 20. * bin.norm().log10(),
            });
        }

        // Soften the band edges for the impulse only. With a unit path
        // the unscaled inverse FFT peaks at the sum of these weights.
        let taper = raised_cosine((hz - start) / start) * raised_cosine((end - hz) / (0.1 * end));
        *bin *= taper;
        weight_sum += f64::from(taper * power / denominator);
    }

    Ok((magnitude, weight_sum as f32))
}

fn raised_cosine(x: f32) -> f32 {
    if x >= 1. {
        1.
    } else {
        0.5 - 0.5 * (std::f32::consts::PI * x).cos()
    }
}
