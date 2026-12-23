//! Audio quantities independent of display scales and device formats.

/// Largest finite absolute sample in an interval. Silence is the default.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SamplePeak(f32);

impl SamplePeak {
    pub fn measure(samples: &[f32]) -> Self {
        Self(
            samples
                .iter()
                .copied()
                .filter(|s| s.is_finite())
                .map(f32::abs)
                .fold(0., f32::max),
        )
    }

    pub fn amplitude(self) -> f32 {
        self.0
    }

    /// Relative to a full-scale amplitude of one. Silence is negative infinity.
    pub fn dbfs(self) -> f32 {
        20. * self.0.log10()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_peak_uses_absolute_amplitude_and_preserves_overs() {
        assert_eq!(SamplePeak::default().dbfs(), f32::NEG_INFINITY);
        assert_eq!(SamplePeak::measure(&[-1., 0.1]).dbfs(), 0.);
        assert!((SamplePeak::measure(&[0.01, -0.1]).dbfs() + 20.).abs() < 0.0001);
        assert!((SamplePeak::measure(&[2.]).dbfs() - 6.0206).abs() < 0.0001);
    }
}
