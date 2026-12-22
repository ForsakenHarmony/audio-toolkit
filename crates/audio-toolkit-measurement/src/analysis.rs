use std::sync::Arc;

use rustfft::{num_complex::Complex32, FftPlanner};
use thiserror::Error;

use crate::{Channel, Sweep, SweepRecording, TransferPoint};

#[derive(Debug, PartialEq)]
pub struct ImpulsePoint {
    pub seconds: f32,
    pub relative_amplitude: f32,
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
    transfer_function: Vec<TransferPoint>,
    /// Band-limited, peak-normalized trace for inspecting arrivals. Its finite
    /// time span and taper make it unsuitable for recovering magnitude or phase.
    pub impulse: Vec<ImpulsePoint>,
}

impl Measurement {
    /// Untapered complex response over the swept band, in increasing frequency order.
    pub fn transfer_function(&self) -> &[TransferPoint] {
        &self.transfer_function
    }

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
    #[error("no usable sweep excitation for the impulse")]
    InsufficientExcitation,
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
        let bin_hz = rate_hz / fft_len as f32;
        let first = (Sweep::START_HZ / f64::from(bin_hz)).ceil() as usize;
        let last = (sweep.end_hz() / f64::from(bin_hz)).floor() as usize;
        let peak_power = reference.iter().map(Complex32::norm_sqr).fold(0., f32::max);
        let transfer_function = (first..=last)
            .map(|i| {
                TransferPoint::from_spectra(
                    i as f32 * bin_hz,
                    reference[i],
                    response[i],
                    peak_power,
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        drop(reference);

        // Reuse the recording FFT buffer for the derived impulse only.
        let impulse_scale = impulse_spectrum(sweep, first, &transfer_function, &mut response)?;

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
            transfer_function,
        })
    }
}

fn impulse_spectrum(
    sweep: Sweep,
    first: usize,
    transfer_function: &[TransferPoint],
    spectrum: &mut [Complex32],
) -> Result<f32, AnalysisError> {
    let start = Sweep::START_HZ as f32;
    let end = sweep.end_hz() as f32;
    let mut weight_sum = 0_f64;
    spectrum.fill(Complex32::default());

    for (i, point) in (first..).zip(transfer_function) {
        let Some(ratio) = point.measured() else {
            continue;
        };

        let taper = raised_cosine((point.hz - start) / start)
            * raised_cosine((end - point.hz) / (0.1 * end));
        // The swept band excludes DC and Nyquist. Each positive frequency
        // and its conjugate contribute equally to the peak of a unit path.
        spectrum[i] = ratio * taper;
        spectrum[spectrum.len() - i] = spectrum[i].conj();
        weight_sum += 2. * f64::from(taper);
    }

    if weight_sum == 0. {
        return Err(AnalysisError::InsufficientExcitation);
    }
    Ok(weight_sum as f32)
}

fn raised_cosine(x: f32) -> f32 {
    if x >= 1. {
        1.
    } else {
        0.5 - 0.5 * (std::f32::consts::PI * x).cos()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{SweepSettings, TransferEstimate};

    #[test]
    fn weak_excitation_keeps_the_raw_ratio_but_does_not_contribute_to_the_impulse() {
        // An eight-point spectrum at 48 kHz has three positive bins below Nyquist.
        let sweep = SweepSettings::default().generator(48_000).unwrap().sweep();
        let zero = Complex32::default();
        let one = Complex32::new(1., 0.);
        let points = [
            TransferPoint::from_spectra(6_000., one, one, 1.).unwrap(),
            TransferPoint::from_spectra(12_000., one / 1024., Complex32::i(), 1.).unwrap(),
            TransferPoint::from_spectra(18_000., zero, one, 1.).unwrap(),
        ];
        let mut spectrum = [one; 8];

        let scale = impulse_spectrum(sweep, 1, &points, &mut spectrum).unwrap();

        assert_eq!(
            points[1].estimate,
            TransferEstimate::WeakExcitation(Complex32::new(0., 1024.))
        );
        assert_eq!(points[2].estimate, TransferEstimate::NoExcitation);
        for point in &points[1..] {
            assert_eq!(point.magnitude_db(), None);
            assert_eq!(point.phase_radians(), None);
        }
        assert_eq!(spectrum, [zero, one, zero, zero, zero, zero, zero, one]);
        assert_eq!(scale, 2.);
        assert_eq!(
            impulse_spectrum(sweep, 2, &points[1..], &mut spectrum),
            Err(AnalysisError::InsufficientExcitation)
        );
    }
}
