use audio_toolkit_measurement::{FakeBackend, SweepCaptureSettings};

use super::common::settings;

pub const RATES: [u32; 4] = [44_100, 48_000, 96_000, 192_000];

pub fn settings_at_rate(fake: &mut FakeBackend, rate: u32) -> SweepCaptureSettings {
    let mut request = settings();
    request.stream.rate_hz = rate;
    fake.config.rate_hz = rate;
    request
}
