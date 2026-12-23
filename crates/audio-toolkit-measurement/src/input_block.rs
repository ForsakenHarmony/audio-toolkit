/// Test a native floating-point input before any narrowing conversion.
#[inline]
pub fn float_reaches_full_scale(sample: f64) -> bool {
    sample.is_finite() && sample.abs() >= 1.0
}

/// Interleaved input and one full-scale flag per device channel. Both buffers
/// are provided by the caller and overwritten by each exchange.
pub struct InputBlock<'a> {
    pub samples: &'a mut [f32],
    pub full_scale: &'a mut [bool],
}

impl<'a> InputBlock<'a> {
    pub fn new(samples: &'a mut [f32], full_scale: &'a mut [bool]) -> Self {
        Self {
            samples,
            full_scale,
        }
    }

    /// Copy interleaved samples and aggregate their native full-scale flags per channel.
    ///
    /// # Panics
    /// Panics if the lengths differ or the buffers do not hold complete frames.
    pub fn copy_converted(&mut self, values: impl ExactSizeIterator<Item = (f32, bool)>) {
        assert_eq!(values.len(), self.samples.len());
        let channels = self.reset_flags();
        for (index, (sample, (value, hit))) in self.samples.iter_mut().zip(values).enumerate() {
            *sample = value;
            self.full_scale[index % channels] |= hit;
        }
    }

    /// Check native `f32` samples written directly into the destination buffer.
    /// Call after mixing all contributions to each channel.
    ///
    /// # Panics
    /// Panics if the buffers do not hold complete frames.
    pub fn check_float_samples(&mut self) {
        let channels = self.reset_flags();

        for frame in self.samples.chunks_exact(channels) {
            for (&sample, flag) in frame.iter().zip(self.full_scale.iter_mut()) {
                *flag |= float_reaches_full_scale(f64::from(sample));
            }
        }
    }

    fn reset_flags(&mut self) -> usize {
        let channels = self.full_scale.len();
        assert!(channels > 0 && self.samples.len().is_multiple_of(channels));

        self.full_scale.fill(false);
        channels
    }
}
