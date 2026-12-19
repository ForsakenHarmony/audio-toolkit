const INSET: f32 = 0.04;

/// Map a positive frequency in Hz to a fraction of the full plot width.
pub fn frequency_x(hz: f32) -> f32 {
    INSET + (1. - 2. * INSET) * (hz / 20.).log10() / 3.
}

/// Convert a width fraction back to Hz, including the margins outside the labeled band.
pub fn frequency_at(x: f32) -> f32 {
    20. * 1000_f32.powf((x - INSET) / (1. - 2. * INSET))
}

/// Format the shared cursor readout in whole Hz.
pub fn format_hz(hz: f32) -> String {
    let n = hz.round() as u32;
    if n < 1000 {
        format!("{n} Hz")
    } else {
        format!("{},{:03} Hz", n / 1000, n % 1000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_round_trips_at_the_band_and_plot_edges() {
        assert!((frequency_x(20.) - 0.04).abs() < 0.00001);
        assert!((frequency_x(20_000.) - 0.96).abs() < 0.00001);
        for x in [0., 0.04, 0.96, 1.] {
            assert!((frequency_x(frequency_at(x)) - x).abs() < 0.00001);
        }
    }
}
