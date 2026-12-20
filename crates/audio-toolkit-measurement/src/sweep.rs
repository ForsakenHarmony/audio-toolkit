use std::{f64::consts::TAU, time::Duration};

use thiserror::Error;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SweepSettings {
    pub peak_dbfs: f32,
    pub lead_in: Duration,
    /// Allow enough silence to capture the path delay and full impulse
    /// response. A shorter tail truncates the return and biases the result.
    pub tail: Duration,
}

impl Default for SweepSettings {
    fn default() -> Self {
        Self {
            peak_dbfs: -30.,
            lead_in: Duration::from_millis(100),
            tail: Duration::from_millis(500),
        }
    }
}

#[derive(Debug, Error, PartialEq)]
pub enum SweepError {
    #[error("playback peak must be between -60 and -6 dBFS")]
    InvalidPeak,
    #[error("sample rate must allow a sweep above 20 Hz")]
    InvalidRate,
    #[error("sweep including silence exceeds the recording limit")]
    TooLong,
}

/// The exact digital stimulus, including silence, used as the timing reference.
#[derive(Debug)]
pub struct Sweep {
    settings: SweepSettings,
    rate_hz: u32,
    samples: Vec<f32>,
}

impl Sweep {
    pub const START_HZ: f64 = 20.;
    pub const SECONDS: usize = 5;

    pub fn lead_in_frames(&self) -> usize {
        self.frames(self.settings.lead_in)
    }

    pub fn tail_frames(&self) -> usize {
        self.frames(self.settings.tail)
    }

    fn frames(&self, duration: Duration) -> usize {
        (duration.as_secs_f64() * f64::from(self.rate_hz)).round() as usize
    }

    pub fn samples(&self) -> &[f32] {
        &self.samples
    }

    pub fn settings(&self) -> SweepSettings {
        self.settings
    }

    pub fn rate_hz(&self) -> u32 {
        self.rate_hz
    }

    pub fn end_hz(&self) -> f64 {
        (0.45 * f64::from(self.rate_hz)).min(20_000.)
    }
}

impl SweepSettings {
    pub fn generate(self, rate_hz: u32) -> Result<Sweep, SweepError> {
        let mut sweep = Sweep {
            settings: self,
            rate_hz,
            samples: Vec::new(),
        };
        if !(-60. ..=-6.).contains(&self.peak_dbfs) {
            return Err(SweepError::InvalidPeak);
        }
        if sweep.end_hz() <= Sweep::START_HZ {
            return Err(SweepError::InvalidRate);
        }
        let duration = Sweep::SECONDS as f64;
        let log_rate = (sweep.end_hz() / Sweep::START_HZ).ln() / duration;
        let amplitude = 10_f64.powf(f64::from(self.peak_dbfs) / 20.);
        // Bound both the capture allocation and the subsequent padded FFT.
        const MAX_FRAMES: usize = 1 << 22;
        let frames = (rate_hz as usize)
            .checked_mul(Sweep::SECONDS)
            .ok_or(SweepError::TooLong)?;
        let lead_in = sweep.lead_in_frames();
        let total = frames
            .checked_add(lead_in)
            .and_then(|n| n.checked_add(sweep.tail_frames()))
            .filter(|&n| n <= MAX_FRAMES)
            .ok_or(SweepError::TooLong)?;
        sweep.samples.resize(total, 0.);
        for (i, sample) in sweep.samples[lead_in..][..frames].iter_mut().enumerate() {
            let time = i as f64 / f64::from(rate_hz);
            // Integrate f(t) = f_start * exp(log_rate * t) to get phase.
            let phase = TAU * Sweep::START_HZ * (log_rate * time).exp_m1() / log_rate;
            *sample = (amplitude * phase.sin()) as f32;
        }
        Ok(sweep)
    }
}
