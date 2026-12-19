//! Map values to track positions independently of their units.

/// A strictly increasing mapping with finite endpoints and an inverse on [0, 1].
pub trait Scale: Copy + 'static {
    /// Map an in-range value to a position from zero to one.
    fn position(self, value: f32) -> f32;
    /// Inverse of position. Endpoints also define the slider's allowed range.
    fn value(self, position: f32) -> f32;
}

#[derive(Clone, Copy)]
pub struct Linear {
    min: f32,
    max: f32,
}

impl Linear {
    pub fn new(min: f32, max: f32) -> Self {
        assert!(min < max && (max - min).is_finite());
        Self { min, max }
    }
}

impl Scale for Linear {
    fn position(self, value: f32) -> f32 {
        (value - self.min) / (self.max - self.min)
    }

    fn value(self, position: f32) -> f32 {
        self.min * (1. - position) + self.max * position
    }
}

#[derive(Clone, Copy)]
pub struct Logarithmic {
    min: f32,
    max: f32,
}

impl Logarithmic {
    pub fn new(min: f32, max: f32) -> Self {
        assert!(min > 0. && min < max && (max / min).is_finite());
        Self { min, max }
    }
}

impl Scale for Logarithmic {
    fn position(self, value: f32) -> f32 {
        (value / self.min).ln() / (self.max / self.min).ln()
    }

    fn value(self, position: f32) -> f32 {
        if position == 1. {
            return self.max;
        }
        self.min * (self.max / self.min).powf(position)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip(scale: impl Scale) {
        for i in 0..=100 {
            let t = i as f32 / 100.;
            assert!((scale.position(scale.value(t)) - t).abs() < 1e-5);
        }
    }

    #[test]
    fn drawing_and_input_use_inverse_scales() {
        let linear = Linear::new(-48., -6.);
        let log = Logarithmic::new(1., 100.);
        assert_eq!(linear.value(0.5), -27.);
        assert_eq!(log.value(0.5), 10.);
        round_trip(linear);
        round_trip(log);
    }
}
