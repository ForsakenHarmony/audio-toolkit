use std::sync::Arc;

use rustfft::{num_complex::Complex64, FftPlanner};
use thiserror::Error;

use crate::TransferPoint;
use audio_toolkit_measurement::{Channel, Sweep, SweepRecording};

#[derive(Debug, PartialEq)]
pub struct ImpulsePoint {
    pub seconds: f64,
    pub relative_amplitude: f64,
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
    impulse: Vec<ImpulsePoint>,
    peak_index: Option<usize>,
}

impl Measurement {
    /// Attach saved traces to their original recording without running an FFT.
    pub fn from_traces(
        source: Arc<SweepRecording>,
        response_input_index: u16,
        transfer_function: Vec<TransferPoint>,
        impulse: Vec<ImpulsePoint>,
    ) -> Result<Self, AnalysisError> {
        let response_position = source
            .inputs()
            .iter()
            .position(|i| i.channel.index == response_input_index)
            .ok_or(AnalysisError::MissingInput(response_input_index))?;
        Ok(Self::new(
            source,
            response_position,
            transfer_function,
            impulse,
        ))
    }

    fn new(
        source: Arc<SweepRecording>,
        response_position: usize,
        transfer_function: Vec<TransferPoint>,
        impulse: Vec<ImpulsePoint>,
    ) -> Self {
        // The project tree displays this for every sweep on every repaint.
        let peak_index = impulse
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| {
                a.relative_amplitude
                    .abs()
                    .total_cmp(&b.relative_amplitude.abs())
            })
            .map(|(index, _)| index);

        Self {
            peak_index,
            source,
            response_position,
            impulse,
            transfer_function,
        }
    }

    /// Check trace coordinates and impulse availability without running an FFT.
    pub fn has_native_traces(&self) -> bool {
        let grid = SweepGrid::new(self.source.playback().sweep);
        if !self
            .transfer_function
            .iter()
            .map(|p| p.hz)
            .eq(grid.bins().map(|(_, hz)| hz))
        {
            return false;
        }
        let has_weight = self
            .transfer_function
            .iter()
            .any(|point| point.measured().is_some() && impulse_taper(grid.sweep, point.hz) > 0.);
        if has_weight {
            self.impulse.iter().map(|p| p.seconds).eq(grid.times())
        } else {
            self.impulse.is_empty()
        }
    }

    /// Untapered complex response over the swept band, in increasing frequency order.
    pub fn transfer_function(&self) -> &[TransferPoint] {
        &self.transfer_function
    }

    /// Band-limited, peak-normalized trace for inspecting arrivals. Weak and
    /// unexcited bins are omitted. The trace is empty if no weighted bins remain.
    /// Use the transfer function for magnitude and phase.
    pub fn impulse(&self) -> &[ImpulsePoint] {
        &self.impulse
    }

    /// Sample with the greatest absolute amplitude, which may be a reflection.
    pub fn impulse_peak(&self) -> Option<&ImpulsePoint> {
        self.peak_index.map(|index| &self.impulse[index])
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

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Error, PartialEq, Eq)]
pub enum AnalysisError {
    #[error("input channel {0} was not recorded")]
    MissingInput(u16),
    #[error("response contains non-finite samples")]
    NonFinite,
    #[error("sweep playback contains non-finite samples")]
    NonFinitePlayback,
    #[error("response exceeded the recording tail, capture again with a longer tail")]
    Truncated,
    #[error("analysis needs a {required}-point FFT, exceeding the configured limit")]
    FftLimit { required: usize },
}

/// Use the generated sweep as the reference. Any recorded input can supply
/// the response, including an electrical loopback used to check the interface.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct SweepAnalysis {
    /// Device channel index, independent of recording order.
    pub response_input_index: u16,
    #[serde(with = "fft_limit")]
    pub max_fft_points: usize,
}

// Keep the unlimited budget portable between 32-bit and 64-bit machines.
mod fft_limit {
    use serde::{de::Error, Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(limit: &usize, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u64(if *limit == usize::MAX {
            u64::MAX
        } else {
            *limit as u64
        })
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<usize, D::Error> {
        match u64::deserialize(deserializer)? {
            u64::MAX => Ok(usize::MAX),
            value => usize::try_from(value)
                .ok()
                .filter(|&limit| limit != usize::MAX)
                .ok_or_else(|| D::Error::custom("FFT limit exceeds the host's supported range")),
        }
    }
}

impl SweepAnalysis {
    /// Increment when the same settings and samples produce a different analysis.
    pub const VERSION: u32 = 1;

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

        let tail_frames = sweep.tail_frames();
        let minimum = source.streams().minimum_round_trip_frames;
        if input.truncated || minimum.is_some_and(|frames| frames > tail_frames) {
            return Err(AnalysisError::Truncated);
        }

        // A larger FFT budget can help only if the samples are usable.
        if input.samples.iter().any(|sample| !sample.is_finite()) {
            return Err(AnalysisError::NonFinite);
        }

        let playback = &source.playback().samples;
        if playback.iter().any(|sample| !sample.is_finite()) {
            return Err(AnalysisError::NonFinitePlayback);
        }

        let grid = SweepGrid::new(sweep);
        if grid.fft_len > self.max_fft_points {
            return Err(AnalysisError::FftLimit {
                required: grid.fft_len,
            });
        }

        let (transfer_function, impulse) = analyze_samples(grid, playback, &input.samples)?;

        Ok(Measurement::new(
            Arc::clone(source),
            response_position,
            transfer_function,
            impulse,
        ))
    }
}

struct SweepGrid {
    sweep: Sweep,
    fft_len: usize,
    bin_hz: f64,
    first: usize,
    last: usize,
}

impl SweepGrid {
    fn new(sweep: Sweep) -> Self {
        // Only delays through the end of the tail have a complete return.
        // Leave a full recording of padding beyond that interval so negative
        // time (e.g. sweep harmonics) cannot wrap into the displayed impulse.
        let fft_len = (sweep.frames() + sweep.tail_frames()).next_power_of_two();
        let bin_hz = f64::from(sweep.rate_hz()) / fft_len as f64;
        Self {
            sweep,
            fft_len,
            bin_hz,
            first: (Sweep::START_HZ / bin_hz).ceil() as usize,
            last: (sweep.end_hz() / bin_hz).floor() as usize,
        }
    }

    fn bins(&self) -> impl Iterator<Item = (usize, f64)> + '_ {
        (self.first..=self.last).map(|i| (i, i as f64 * self.bin_hz))
    }

    fn times(&self) -> impl Iterator<Item = f64> + '_ {
        let rate = f64::from(self.sweep.rate_hz());
        (0..=self.sweep.tail_frames()).map(move |i| i as f64 / rate)
    }
}

fn analyze_samples(
    grid: SweepGrid,
    playback: &[f32],
    input: &[f32],
) -> Result<(Vec<TransferPoint>, Vec<ImpulsePoint>), AnalysisError> {
    let fft_len = grid.fft_len;
    let mut planner = FftPlanner::new();
    let forward = planner.plan_fft_forward(fft_len);

    let spectrum = |samples: &[f32]| {
        let mut bins = vec![Complex64::default(); fft_len];
        for (bin, sample) in bins.iter_mut().zip(samples) {
            bin.re = f64::from(*sample);
        }

        forward.process(&mut bins);
        bins
    };

    // Include identical lead-in and tail in both transforms so division
    // cancels the stimulus phase, leaving only the measurement path delay.
    let reference = spectrum(playback);
    let mut response = spectrum(input);

    let peak_power = reference.iter().map(Complex64::norm_sqr).fold(0., f64::max);
    let transfer_function = grid
        .bins()
        .map(|(i, hz)| TransferPoint::from_spectra(hz, reference[i], response[i], peak_power))
        .collect::<Result<Vec<_>, _>>()?;
    drop(reference);

    // Reuse the recording FFT buffer for the derived impulse only.
    let impulse_scale = impulse_spectrum(grid.sweep, grid.first, &transfer_function, &mut response);
    if impulse_scale == 0. {
        return Ok((transfer_function, Vec::new()));
    }

    planner.plan_fft_inverse(fft_len).process(&mut response);
    // Borrow the bins so collecting the short impulse cannot retain the full FFT allocation.
    let impulse = response
        .iter()
        .zip(grid.times())
        .map(|(bin, seconds)| ImpulsePoint {
            seconds,
            relative_amplitude: bin.re / impulse_scale,
        })
        .collect();

    Ok((transfer_function, impulse))
}

fn impulse_spectrum(
    sweep: Sweep,
    first: usize,
    transfer_function: &[TransferPoint],
    spectrum: &mut [Complex64],
) -> f64 {
    let mut weight_sum = 0.;
    spectrum.fill(Complex64::default());

    for (i, point) in (first..).zip(transfer_function) {
        let Some(ratio) = point.measured() else {
            continue;
        };

        let taper = impulse_taper(sweep, point.hz);
        // The swept band excludes DC and Nyquist. Each positive frequency
        // and its conjugate contribute equally to the peak of a unit path.
        spectrum[i] = ratio * taper;
        spectrum[spectrum.len() - i] = spectrum[i].conj();
        weight_sum += 2. * taper;
    }

    weight_sum
}

fn impulse_taper(sweep: Sweep, hz: f64) -> f64 {
    let start = Sweep::START_HZ;
    let end = sweep.end_hz();
    raised_cosine((hz - start) / start) * raised_cosine((end - hz) / (0.1 * end))
}

fn raised_cosine(x: f64) -> f64 {
    if x >= 1. {
        1.
    } else {
        0.5 - 0.5 * (std::f64::consts::PI * x).cos()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TransferEstimate;
    use audio_toolkit_measurement::SweepSettings;

    #[test]
    fn weak_excitation_keeps_the_raw_ratio_but_does_not_contribute_to_the_impulse() {
        // An eight-point spectrum at 48 kHz has three positive bins below Nyquist.
        let sweep = SweepSettings::default().generator(48_000).unwrap().sweep();
        let zero = Complex64::default();
        let one = Complex64::new(1., 0.);
        let points = [
            TransferPoint::from_spectra(6_000., one, one, 1.).unwrap(),
            TransferPoint::from_spectra(12_000., one / 1024., Complex64::i(), 1.).unwrap(),
            TransferPoint::from_spectra(18_000., zero, one, 1.).unwrap(),
        ];
        let mut spectrum = [one; 8];

        let scale = impulse_spectrum(sweep, 1, &points, &mut spectrum);

        assert_eq!(
            points[1].estimate,
            TransferEstimate::WeakExcitation(Complex64::new(0., 1024.))
        );
        assert_eq!(points[2].estimate, TransferEstimate::NoExcitation);
        for point in &points[1..] {
            assert_eq!(point.magnitude_db(), None);
            assert_eq!(point.phase_radians(), None);
        }
        assert_eq!(spectrum, [zero, one, zero, zero, zero, zero, zero, one]);
        assert_eq!(scale, 2.);
    }

    #[test]
    fn unavailable_impulse_keeps_the_weak_transfer_function() {
        let sweep = SweepSettings::default().generator(48_000).unwrap().sweep();
        // A Nyquist tone leaves only weak leakage in the swept band. A
        // unit loopback must still retain those ratios without attenuation.
        let samples = [0.5, -0.5].repeat(sweep.frames() / 2);

        let (transfer, impulse) =
            analyze_samples(SweepGrid::new(sweep), &samples, &samples).unwrap();

        assert!(impulse.is_empty());
        assert!(transfer.iter().all(|p| p.magnitude_db().is_none()));
        assert!(transfer.iter().any(|p| matches!(
            p.estimate, TransferEstimate::WeakExcitation(ratio)
                if (ratio - 1.).norm() < 1e-5
        )));
    }
}
