use audio_toolkit_measurement::SweepSettings;
use std::time::Duration;

fn peak_amplitude(samples: &[f32]) -> f32 {
    samples.iter().copied().map(f32::abs).fold(0., f32::max)
}

#[test]
fn logarithmic_sweep_has_a_five_second_stimulus_between_silent_intervals() {
    let settings = SweepSettings {
        lead_in: Duration::from_millis(10),
        tail: Duration::from_millis(20),
        ..Default::default()
    };
    let sweep = settings.generate(48_000).unwrap();
    let samples = sweep.samples();
    assert_eq!(samples.len(), 480 + 240_000 + 960);
    assert_eq!(sweep.end_hz(), 20_000.);
    assert_eq!(samples[..480], [0.; 480]);
    assert_eq!(samples[480 + 240_000..], [0.; 960]);
    let peak = peak_amplitude(samples);
    assert!((peak - 0.03162278).abs() < 1e-6);
    // The geometric midpoint of 20 Hz and 20 kHz is about 632 Hz.
    let middle = &samples[480 + 117_600..480 + 122_400];
    let cycles = middle
        .windows(2)
        .filter(|w| w[0] <= 0. && w[1] > 0.)
        .count();
    assert!((63..=64).contains(&cycles));
}

#[test]
fn sweep_obeys_the_rate_and_playback_limits() {
    let mut settings = SweepSettings::default();
    for dbfs in [-60., -6.] {
        settings.peak_dbfs = dbfs;
        let sweep = settings.generate(32_000).unwrap();
        assert_eq!(sweep.end_hz(), 14_400.);
        let peak = peak_amplitude(sweep.samples());
        assert!((20. * peak.log10() - dbfs).abs() < 0.001);
    }
    for dbfs in [-60.1, -5.9, f32::NAN] {
        settings.peak_dbfs = dbfs;
        assert!(settings.generate(48_000).is_err());
    }
    settings.peak_dbfs = -30.;
    for rate in [0, 44, u32::MAX] {
        assert!(settings.generate(rate).is_err());
    }
    settings.tail = Duration::MAX;
    assert!(settings.generate(48_000).is_err());
}
