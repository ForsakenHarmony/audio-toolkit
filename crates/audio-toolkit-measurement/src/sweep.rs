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

/// Sweep parameters resolved at the recording rate, including both silent intervals.
#[derive(Clone, Copy, Debug)]
pub struct Sweep {
    settings: SweepSettings,
    rate_hz: u32,
    frames: usize,
}

pub(crate) fn fractional_frames(duration: Duration, rate_hz: u32) -> f64 {
    duration.as_secs_f64() * f64::from(rate_hz)
}

impl Sweep {
    pub const START_HZ: f64 = 20.;
    pub const SECONDS: usize = 5;

    pub fn lead_in_frames(&self) -> usize {
        fractional_frames(self.settings.lead_in, self.rate_hz).round() as usize
    }

    pub fn tail_frames(&self) -> usize {
        fractional_frames(self.settings.tail, self.rate_hz).round() as usize
    }

    pub fn frames(&self) -> usize {
        self.frames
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
    pub fn generator(self, rate_hz: u32) -> Result<SweepGenerator, SweepError> {
        let mut sweep = Sweep {
            settings: self,
            rate_hz,
            frames: 0,
        };

        if !(-60.0..=-6.0).contains(&self.peak_dbfs) {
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
        let sweep_frames = (rate_hz as usize)
            .checked_mul(Sweep::SECONDS)
            .ok_or(SweepError::TooLong)?;

        let lead_in = sweep.lead_in_frames();
        let total = sweep_frames
            .checked_add(lead_in)
            .and_then(|n| n.checked_add(sweep.tail_frames()))
            .filter(|&n| n <= MAX_FRAMES)
            .ok_or(SweepError::TooLong)?;
        sweep.frames = total;

        Ok(SweepGenerator {
            sweep,
            position: 0,
            log_rate,
            amplitude,
            lead_in,
            end: lead_in + sweep_frames,
        })
    }
}

/// Render the next mono block. The caller decides when to stop requesting audio.
pub trait SignalGenerator {
    fn render(&mut self, output: &mut [f32]);
}

pub struct SweepGenerator {
    sweep: Sweep,
    position: usize,
    log_rate: f64,
    amplitude: f64,
    lead_in: usize,
    end: usize,
}

impl SweepGenerator {
    pub fn sweep(&self) -> Sweep {
        self.sweep
    }
}

impl SignalGenerator for SweepGenerator {
    fn render(&mut self, output: &mut [f32]) {
        for sample in output {
            *sample = if (self.lead_in..self.end).contains(&self.position) {
                let time = (self.position - self.lead_in) as f64 / f64::from(self.sweep.rate_hz);

                // Integrate f(t) = f_start * exp(log_rate * t) to get phase.
                let phase = TAU * Sweep::START_HZ * (self.log_rate * time).exp_m1() / self.log_rate;
                (self.amplitude * phase.sin()) as f32
            } else {
                0.
            };

            self.position = self.position.saturating_add(1);
        }
    }
}
