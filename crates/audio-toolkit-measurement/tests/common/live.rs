//! Aligned mixer feed and microphone samples for the live analysis studies.

pub const RATE: usize = 48_000;
pub const SEED: u32 = 42;

pub struct Pair {
    pub reference: Vec<f32>,
    pub microphone: Vec<f32>,
}

// Mulberry32, as in the overlap experiment in docs/live-transfer-averaging.md.
pub fn noise(mut seed: u32) -> impl Iterator<Item = f32> {
    std::iter::from_fn(move || {
        seed = seed.wrapping_add(0x6d2b79f5);
        let mut z = (seed ^ (seed >> 15)).wrapping_mul(seed | 1);
        z ^= z.wrapping_add((z ^ (z >> 7)).wrapping_mul(z | 61));
        Some(((z ^ (z >> 14)) as f64 / 2_147_483_648. - 1.) as f32)
    })
}

/// Split the feed before the system. Reference input noise never drives the microphone.
pub fn record(
    feed: Vec<f32>,
    taps: &[(usize, f32)],
    gain: impl Fn(usize) -> f32,
    reference_noise: f32,
    microphone_noise: f32,
) -> Pair {
    let microphone = (0..feed.len())
        .zip(noise(SEED + 2))
        .map(|(frame, n)| {
            let response: f32 = taps
                .iter()
                .filter_map(|&(delay, level)| frame.checked_sub(delay).map(|i| feed[i] * level))
                .sum();
            gain(frame) * response + microphone_noise * n
        })
        .collect();
    let reference = feed
        .into_iter()
        .zip(noise(SEED + 1))
        .map(|(x, n)| x + reference_noise * n)
        .collect();
    Pair {
        reference,
        microphone,
    }
}
