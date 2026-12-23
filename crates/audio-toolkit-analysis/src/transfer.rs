use rustfft::num_complex::Complex32;

use crate::AnalysisError;

/// One positive-frequency bin of the measured transfer function.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransferPoint {
    pub hz: f32,
    pub estimate: TransferEstimate,
}

/// Excitation describes the generated sweep only. Even a well-excited
/// frequency can have a poor signal-to-noise ratio in the recording.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TransferEstimate {
    /// Unweighted ratio of recorded input to generated output.
    Measured(Complex32),
    /// The same raw ratio, with stimulus power below -50 dB relative to its peak bin.
    WeakExcitation(Complex32),
    /// The stimulus is zero, so the ratio is undefined.
    NoExcitation,
}

impl TransferPoint {
    /// Magnitude relative to the digital stimulus. Silence is negative infinity.
    /// Insufficient excitation leaves a gap in the trace.
    pub fn magnitude_db(&self) -> Option<f32> {
        self.measured().map(|ratio| 20. * ratio.norm().log10())
    }

    /// Phase angle in radians (−π to π), including uncalibrated path delay.
    /// Undefined for silence or insufficient excitation.
    pub fn phase_radians(&self) -> Option<f32> {
        self.measured()
            .filter(|ratio| *ratio != Complex32::default())
            .map(|ratio| ratio.arg())
    }

    pub(crate) fn measured(&self) -> Option<Complex32> {
        match self.estimate {
            TransferEstimate::Measured(ratio) => Some(ratio),
            TransferEstimate::WeakExcitation(_) | TransferEstimate::NoExcitation => None,
        }
    }

    pub(crate) fn from_spectra(
        hz: f32,
        stimulus: Complex32,
        recorded: Complex32,
        peak_power: f32,
    ) -> Result<Self, AnalysisError> {
        let power = stimulus.norm_sqr();
        let estimate = if power == 0. {
            TransferEstimate::NoExcitation
        } else {
            let ratio = recorded * stimulus.conj() / power;
            if !ratio.is_finite() {
                return Err(AnalysisError::NonFinite);
            }

            if power < peak_power * 1e-5 {
                TransferEstimate::WeakExcitation(ratio)
            } else {
                TransferEstimate::Measured(ratio)
            }
        };

        Ok(Self { hz, estimate })
    }
}
