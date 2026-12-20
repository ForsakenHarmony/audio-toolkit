mod common;
use audio_toolkit_measurement::{
    capture, Acquisition, ConfigurationError, MeasurementPath, Progress, Sweep, Transport,
};
use common::{loopback, settings};

struct Input(fn(&mut Acquisition));

impl Transport for Input {
    type Error = ConfigurationError;

    fn acquire(
        &mut self,
        path: &MeasurementPath,
        sweep: &Sweep,
        progress: &mut dyn FnMut(Progress),
    ) -> Result<Acquisition, Self::Error> {
        let mut acquired = loopback().acquire(path, sweep, progress)?;
        (self.0)(&mut acquired);
        Ok(acquired)
    }
}

#[test]
fn distortion_does_not_wrap_into_a_late_reflection() {
    let mut request = settings();
    request.sweep.tail = std::time::Duration::from_millis(250);
    let mut nonlinear = Input(|acquired| {
        // Add a second harmonic at one percent of the stimulus amplitude.
        let amplitude = 0.03162278;
        for x in &mut acquired.samples {
            if *x != 0. {
                *x += 0.01 * amplitude * (1. - 2. * (*x / amplitude).powi(2));
            }
        }
    });
    let source = capture(&mut nonlinear, &request, |_| {}).unwrap();
    let result = source.analyze().unwrap();
    let late = result
        .impulse
        .iter()
        .filter(|p| p.seconds > 0.01)
        .map(|p| p.relative_amplitude.abs())
        .fold(0., f32::max);
    assert!(late < 0.001, "unexpected late peak {late}");
    assert_eq!(result.impulse.len(), source.sweep().tail_frames() + 1);
}

#[test]
fn incomplete_input_never_becomes_a_recording() {
    let mut short = Input(|acquired| {
        acquired.samples.pop();
    });
    let result = capture(&mut short, &settings(), |_| {});
    assert!(
        matches!(result, Err(audio_toolkit_measurement::CaptureError::FrameCount {actual, expected}) if actual + 1 == expected)
    );
}

#[test]
fn non_finite_input_survives_failed_analysis() {
    let mut invalid = Input(|acquired| acquired.samples[5] = f32::NAN);
    let source = capture(&mut invalid, &settings(), |_| {}).unwrap();
    assert!(matches!(
        source.analyze(),
        Err(audio_toolkit_measurement::AnalysisError::NonFinite)
    ));
    assert!(source.samples()[5].is_nan());
}

#[test]
fn retained_input_identifies_the_channel_role_and_stream_timing() {
    use std::time::Duration;
    let mut timed = Input(|acquired| {
        acquired.streams.input.first_sample_time = Some(Duration::from_secs(3));
        acquired.streams.output.first_sample_time = Some(Duration::from_secs(4));
    });
    let mut request = settings();
    request.path.input_role = audio_toolkit_measurement::InputRole::ElectricalLoopback;
    let source = capture(&mut timed, &request, |_| {}).unwrap();
    let [input] = source.inputs();
    assert_eq!(input.channel, &request.path.input);
    assert_eq!(input.role, request.path.input_role);
    assert_eq!(input.samples, source.sweep().samples());
    assert_eq!(
        source.streams().input.first_sample_time,
        Some(Duration::from_secs(3))
    );
    assert_eq!(
        source.streams().output.first_sample_time,
        Some(Duration::from_secs(4))
    );
}
