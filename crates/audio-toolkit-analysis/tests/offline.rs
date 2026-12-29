use std::{sync::Arc, time::Duration};

use audio_toolkit_analysis::{AnalysisError, SweepAnalysis};
use audio_toolkit_measurement::{
    Channel, DuplexConfig, DuplexInfo, RecordedInput, SignalGenerator, StreamInfo, SweepPlayback,
    SweepRecording, SweepSettings,
};

fn recording_parts(
    minimum_round_trip_frames: Option<usize>,
) -> (DuplexConfig, DuplexInfo, SweepPlayback, RecordedInput) {
    let config = DuplexConfig {
        host: "CoreAudio".into(),
        input_device: "usb".into(),
        output_device: "usb".into(),
        rate_hz: 44_100,
    };

    let stream = StreamInfo {
        device_description: "USB interface".into(),
        rate_hz: config.rate_hz,
        channels: 4,
        format: "i16".into(),
        buffer_frames: Some(256),
        first_sample_time: Some(Duration::from_secs(8)),
    };
    let streams = DuplexInfo {
        input: stream.clone(),
        output: StreamInfo {
            first_sample_time: Some(Duration::from_millis(8002)),
            ..stream
        },
        minimum_round_trip_frames: minimum_round_trip_frames.map(|frames| frames as u64),
    };

    let settings = SweepSettings {
        tail: Duration::from_secs_f64(100. / f64::from(config.rate_hz)),
        ..SweepSettings::default()
    };

    let mut generator = settings.generator(config.rate_hz).unwrap();
    let sweep = generator.sweep();
    let mut samples = vec![0.; sweep.frames()];
    generator.render(&mut samples);

    // A regenerated reference would reverse the polarity of the measured peak.
    for sample in &mut samples {
        *sample = -*sample;
    }

    let mut response = vec![0.; samples.len()];
    let delay = minimum_round_trip_frames.unwrap_or(0).max(100);
    response[delay..].copy_from_slice(&samples[..samples.len() - delay]);

    let playback = SweepPlayback {
        output: Channel {
            index: 2,
            description: "Line out".into(),
        },
        sweep,
        samples,
    };

    let input = RecordedInput {
        channel: Channel {
            index: 3,
            description: "Mic".into(),
        },
        samples: response,
        reached_full_scale: true,
        truncated: false,
    };

    (config, streams, playback, input)
}

fn recording(minimum_round_trip_frames: Option<usize>) -> Arc<SweepRecording> {
    let (config, streams, playback, input) = recording_parts(minimum_round_trip_frames);
    Arc::new(SweepRecording::from_samples(config, streams, playback, vec![input]).unwrap())
}

#[test]
fn retry_uses_the_supplied_reference_and_original_recording_without_a_backend() {
    let source = recording(Some(88));
    let mut analysis = SweepAnalysis::new(3);
    analysis.max_fft_points = 1024;

    assert!(matches!(
        analysis.analyze(&source),
        Err(AnalysisError::FftLimit { .. })
    ));

    let measurement = SweepAnalysis::new(3).analyze(&source).unwrap();

    assert!(Arc::ptr_eq(measurement.source(), &source));
    assert_eq!(source.config().input_device, "usb");
    assert_eq!(source.config().rate_hz, 44_100);
    assert_eq!(
        source.streams().input.first_sample_time,
        Some(Duration::from_secs(8))
    );
    assert_eq!(
        source.streams().output.first_sample_time,
        Some(Duration::from_millis(8002))
    );
    assert_eq!(source.streams().minimum_round_trip_frames, Some(88));
    assert_eq!(source.playback().output.index, 2);
    assert_eq!(source.inputs()[0].channel.description, "Mic");
    assert!(source.inputs()[0].reached_full_scale);
    let peak = measurement.impulse_peak().unwrap();
    assert_eq!(peak.seconds, 100. / 44_100.);
    assert!((peak.relative_amplitude - 1.).abs() < 0.001);
}

#[test]
fn a_known_minimum_beyond_the_tail_establishes_truncation() {
    let analysis = SweepAnalysis::new(3);
    let source = recording(Some(101));
    assert_eq!(source.playback().sweep.tail_frames(), 100);

    let result = analysis.analyze(&source);

    assert!(matches!(result, Err(AnalysisError::Truncated)));
    assert!(source.inputs()[0].reached_full_scale);
    assert!(!source.inputs()[0].truncated);

    for minimum in [Some(100), None] {
        let measurement = analysis.analyze(&recording(minimum)).unwrap();
        assert_eq!(measurement.impulse_peak().unwrap().seconds, 100. / 44_100.);
    }
}

#[test]
fn non_finite_playback_is_distinct_from_a_bad_response() {
    let (config, streams, mut playback, input) = recording_parts(None);
    playback.samples[1000] = f32::NAN;
    let source =
        Arc::new(SweepRecording::from_samples(config, streams, playback, vec![input]).unwrap());

    let error = SweepAnalysis::new(3).analyze(&source).unwrap_err();

    assert_eq!(error, AnalysisError::NonFinitePlayback);
    assert!(source.playback().samples[1000].is_nan());
}

#[test]
fn a_small_fft_budget_does_not_hide_unusable_recorded_samples() {
    let (config, streams, playback, mut input) = recording_parts(None);
    input.samples[1000] = f32::NAN;
    let source =
        Arc::new(SweepRecording::from_samples(config, streams, playback, vec![input]).unwrap());
    let mut analysis = SweepAnalysis::new(3);
    analysis.max_fft_points = 1;

    let error = analysis.analyze(&source).unwrap_err();

    assert_eq!(error, AnalysisError::NonFinite);
}
