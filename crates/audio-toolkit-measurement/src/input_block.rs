use cpal::{I24, U24};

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

    /// Convert one interleaved block and record hits before rounding to `f32`.
    ///
    /// # Panics
    /// Panics if the lengths differ or the buffers do not hold complete frames.
    pub fn copy_from<T: InputSample>(&mut self, native: &[T]) {
        assert_eq!(native.len(), self.samples.len());

        self.copy_converted(native.iter().map(|sample| sample.convert()));
    }

    pub(crate) fn copy_converted(&mut self, values: impl Iterator<Item = (f32, bool)>) {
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
                *flag |= sample.reaches_full_scale();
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

/// Detect full scale in the device format independently of rounding during conversion.
pub trait InputSample: Copy {
    /// Either integer endpoint or a finite floating-point magnitude of at least one.
    fn reaches_full_scale(self) -> bool;
    /// Center the sample on zero and preserve values outside the nominal range.
    fn normalized(self) -> f32;

    fn convert(self) -> (f32, bool) {
        let hit = self.reaches_full_scale();
        (self.normalized(), hit)
    }
}

macro_rules! pcm_integer {
    ($($ty:ty),+) => {$(
        impl InputSample for $ty {
            fn reaches_full_scale(self) -> bool {
                self == Self::MIN || self == Self::MAX
            }

            fn normalized(self) -> f32 {
                cpal::Sample::to_sample(self)
            }
        }
    )+};
}

pcm_integer!(i8, i16, i32, i64, u8, u16, u32, u64);

// CPAL stores 24-bit PCM in the low three bytes of a native word. ALSA
// can leave padding in the fourth byte, including on negative samples.
const PCM24_MIDPOINT: i32 = 1 << 23;

fn signed_24(sample: I24) -> i32 {
    (sample.inner() << 8) >> 8
}

fn unsigned_24(sample: U24) -> i32 {
    sample.inner() & 0x00ff_ffff
}

impl InputSample for I24 {
    fn reaches_full_scale(self) -> bool {
        let value = signed_24(self);
        value == -PCM24_MIDPOINT || value == PCM24_MIDPOINT - 1
    }

    fn normalized(self) -> f32 {
        signed_24(self) as f32 / PCM24_MIDPOINT as f32
    }
}

impl InputSample for U24 {
    fn reaches_full_scale(self) -> bool {
        matches!(unsigned_24(self), 0 | 0x00ff_ffff)
    }

    fn normalized(self) -> f32 {
        (unsigned_24(self) - PCM24_MIDPOINT) as f32 / PCM24_MIDPOINT as f32
    }
}

impl InputSample for f64 {
    fn reaches_full_scale(self) -> bool {
        self.is_finite() && self.abs() >= 1.0
    }

    fn normalized(self) -> f32 {
        self as f32
    }
}

impl InputSample for f32 {
    fn reaches_full_scale(self) -> bool {
        self.is_finite() && self.abs() >= 1.0
    }

    fn normalized(self) -> f32 {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn float_full_scale_includes_both_polarities_and_preserves_overs() {
        let mut samples = [0.0; 6];
        let mut flags = [false; 6];
        let mut block = InputBlock::new(&mut samples, &mut flags);
        let below = 1.0_f32.next_down();
        let native = [-1.25, -1.0, -below, below, 1.0, 1.25];

        block.copy_from(&native);

        assert_eq!(block.full_scale, &[true, true, false, false, true, true]);
        assert_eq!(block.samples, &native);
    }

    #[test]
    fn integer_endpoints_are_checked_before_normalizing() {
        let mut samples = [0.0; 4];
        let mut flags = [false; 4];
        let mut block = InputBlock::new(&mut samples, &mut flags);

        block.copy_from(&[i16::MIN, i16::MIN + 1, i16::MAX - 1, i16::MAX]);

        assert_eq!(flags, [true, false, false, true]);
        assert_eq!(samples[0], -1.0);
        assert_eq!(samples[3], 32_767.0 / 32_768.0);
    }

    #[test]
    fn rounding_to_one_does_not_trigger_a_warning() {
        let mut samples = [0.0; 4];
        let mut flags = [true; 4];
        let mut block = InputBlock::new(&mut samples, &mut flags);

        block.copy_from(&[i32::MIN, i32::MIN + 1, i32::MAX - 1, i32::MAX]);

        assert_eq!(samples, [-1.0, -1.0, 1.0, 1.0]);
        assert_eq!(flags, [true, false, false, true]);
    }

    #[test]
    fn unsigned_pcm_is_centered_on_its_midpoint() {
        let mut samples = [0.0; 5];
        let mut flags = [false; 5];
        let mut block = InputBlock::new(&mut samples, &mut flags);

        block.copy_from(&[0_u16, 1, 32_768, 65_534, 65_535]);

        assert_eq!(flags, [true, false, false, false, true]);
        assert_eq!(samples[0], -1.0);
        assert_eq!(samples[2], 0.0);
        assert_eq!(samples[4], 32_767.0 / 32_768.0);
    }

    #[test]
    fn padding_in_24_bit_containers_does_not_change_samples_or_flags() {
        fn check<T: InputSample>(values: [T; 7]) {
            let mut samples = [0.; 7];
            let mut flags = [false; 7];

            InputBlock::new(&mut samples, &mut flags).copy_from(&values);

            let lsb = 1. / 8_388_608.;
            assert_eq!(
                samples,
                [-1., -1. + lsb, -0.5, 0., 0.5, 1. - 2. * lsb, 1. - lsb]
            );
            assert_eq!(flags, [true, false, false, false, false, false, true]);
        }

        // Reproduce the raw words CPAL can receive, including a zero-padded
        // negative minimum and a nonzero high byte on unsigned silence.
        for padding in [0_u32, 0x5a00_0000, 0xff00_0000] {
            let signed = [
                0x800000, 0x800001, 0xc00000, 0, 0x400000, 0x7ffffe, 0x7fffff,
            ];
            let unsigned = [0, 1, 0x400000, 0x800000, 0xc00000, 0xfffffe, 0xffffff];

            check(signed.map(|word| I24::new_unchecked((padding | word) as i32)));
            check(unsigned.map(|word| U24::new_unchecked((padding | word) as i32)));
        }
    }

    #[test]
    fn pcm_endpoints_are_distinct_from_their_nearest_in_range_samples() {
        fn check<T: InputSample>(values: [T; 4]) {
            let mut samples = [0.; 4];
            let mut flags = [false; 4];

            InputBlock::new(&mut samples, &mut flags).copy_from(&values);

            assert_eq!(flags, [true, false, false, true]);
            assert_eq!(samples[0], -1.);
            assert!(samples[1] < -0.98 && samples[2] > 0.98);
        }
        check([i8::MIN, -127, 126, i8::MAX]);
        check([0_u8, 1, 254, 255]);
        check([-8_388_608, -8_388_607, 8_388_606, 8_388_607].map(I24::new_unchecked));
        check([0, 1, 16_777_214, 16_777_215].map(U24::new_unchecked));
        check([0_u32, 1, u32::MAX - 1, u32::MAX]);
        check([i64::MIN, i64::MIN + 1, i64::MAX - 1, i64::MAX]);
        check([0_u64, 1, u64::MAX - 1, u64::MAX]);
        check([-1_f64, -1_f64.next_down(), 1_f64.next_down(), 1.]);
    }
}
