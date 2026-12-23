use std::{sync::Arc, time::Duration};

use audio_toolkit_analysis::{AnalysisError, SweepAnalysis};
use audio_toolkit_measurement::{
    Channel, DuplexConfig, DuplexInfo, RecordedInput, SignalGenerator, StreamInfo, SweepPlayback,
    SweepRecording, SweepSettings,
};

#[test]
fn retry_uses_the_supplied_reference_and_original_recording_without_a_backend() {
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
        minimum_round_trip_frames: Some(88),
    };

    let mut generator = SweepSettings::default().generator(config.rate_hz).unwrap();
    let sweep = generator.sweep();
    let mut samples = vec![0.; sweep.frames()];
    generator.render(&mut samples);
    // A regenerated reference would reverse the polarity of the measured peak.
    for sample in &mut samples {
        *sample = -*sample;
    }
    let mut response = vec![0.; samples.len()];
    response[100..].copy_from_slice(&samples[..samples.len() - 100]);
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

    let source = Arc::new(
        SweepRecording::from_samples(config.clone(), streams, playback, vec![input]).unwrap(),
    );
    let mut analysis = SweepAnalysis::new(3);
    analysis.max_fft_points = 1024;
    assert!(matches!(
        analysis.analyze(&source),
        Err(AnalysisError::FftLimit { .. })
    ));

    let measurement = SweepAnalysis::new(3).analyze(&source).unwrap();

    assert!(Arc::ptr_eq(measurement.source(), &source));
    assert_eq!(source.config(), &config);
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
