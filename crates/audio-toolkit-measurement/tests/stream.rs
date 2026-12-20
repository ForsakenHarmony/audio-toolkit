mod common;
use audio_toolkit_measurement::{
    AnalysisError, AudioBackend, AudioStream, Capture, CaptureError, ConfigurationError,
    FakeStream, InputRole, Progress, RequiredChannels, Stimulus, StreamConfig, Streams,
    SweepAnalysis,
};
use common::{loopback, settings};
use std::time::Duration;

/// Wrap the loopback stream to supply timing, distortion and input errors.
struct Input<F>(F);

struct InputStream<F> {
    inner: FakeStream,
    metadata: Streams,
    process: F,
}

impl<F: FnMut(&mut [f32], usize) -> usize + Clone> AudioBackend for Input<F> {
    type Error = ConfigurationError;
    type Stream = InputStream<F>;

    fn prepare(
        &mut self,
        config: &StreamConfig,
        required: RequiredChannels,
    ) -> Result<Self::Stream, Self::Error> {
        assert_eq!(
            required,
            RequiredChannels {
                highest_input: 1,
                highest_output: 2
            }
        );
        let inner = loopback().prepare(config, required)?;
        let mut metadata = inner.streams().clone();
        metadata.input.first_sample_time = Some(Duration::from_secs(3));
        metadata.output.first_sample_time = Some(Duration::from_secs(4));
        Ok(InputStream {
            inner,
            metadata,
            process: self.0.clone(),
        })
    }
}

impl<F: FnMut(&mut [f32], usize) -> usize> AudioStream for InputStream<F> {
    type Error = ConfigurationError;

    fn streams(&self) -> &Streams {
        &self.metadata
    }

    fn exchange(&mut self, output: &[f32], input: &mut [f32]) -> Result<usize, Self::Error> {
        let frames = self.inner.exchange(output, input)?;
        Ok((self.process)(input, frames))
    }
}

#[test]
fn distortion_does_not_wrap_into_a_late_reflection() {
    let mut request = settings();
    request.sweep.tail = std::time::Duration::from_millis(250);
    let mut nonlinear = Input(|samples: &mut [f32], frames| {
        // Add a second harmonic at one percent of the stimulus amplitude.
        let amplitude = 0.03162278;
        for x in samples.iter_mut() {
            if *x != 0. {
                *x += 0.01 * amplitude * (1. - 2. * (*x / amplitude).powi(2));
            }
        }
        frames
    });
    let source = Capture::new(request).run(&mut nonlinear).unwrap();
    let result = SweepAnalysis::new(1).analyze(&source).unwrap();
    let late = result
        .impulse
        .iter()
        .filter(|p| p.seconds > 0.01)
        .map(|p| p.relative_amplitude.abs())
        .fold(0., f32::max);
    assert!(late < 0.001, "unexpected late peak {late}");
    let Stimulus::LogSweep(sweep) = source.stimulus();
    assert_eq!(result.impulse.len(), sweep.tail_frames() + 1);
}

#[test]
fn incomplete_input_never_becomes_a_recording() {
    let mut short = Input(|_: &mut [f32], frames: usize| frames - 1);
    let job = Capture::new(settings());
    let control = job.control();
    let result = job.run(&mut short);
    assert_eq!(control.progress(), Progress::Failed);
    assert!(
        matches!(result, Err(CaptureError::FrameCount {actual, expected}) if actual + 1 == expected)
    );
}

#[test]
fn non_finite_input_survives_failed_analysis() {
    let mut invalid = Input(|samples: &mut [f32], frames| {
        samples[1] = f32::NAN;
        frames
    });
    let source = Capture::new(settings()).run(&mut invalid).unwrap();
    assert!(matches!(
        SweepAnalysis::new(1).analyze(&source),
        Err(AnalysisError::NonFinite)
    ));
    assert!(source.inputs()[0].samples[0].is_nan());
}

#[test]
fn retained_input_identifies_the_channel_role_and_stream_timing() {
    let mut timed = Input(|_: &mut [f32], frames: usize| frames);
    let mut request = settings();
    request.inputs[0].role = InputRole::ElectricalLoopback;
    let source = Capture::new(request.clone()).run(&mut timed).unwrap();
    let [input] = source.inputs() else {
        panic!("expected one input")
    };
    assert_eq!(input.channel, request.inputs[0].channel);
    assert_eq!(input.role, request.inputs[0].role);
    assert_eq!(input.samples, source.playback());
    assert_eq!(
        source.streams().input.first_sample_time,
        Some(Duration::from_secs(3))
    );
    assert_eq!(
        source.streams().output.first_sample_time,
        Some(Duration::from_secs(4))
    );
}

#[test]
fn a_controller_can_stop_a_worker_without_owning_the_stream() {
    use std::sync::mpsc;
    let (tx, rx) = mpsc::sync_channel(0);
    let capture = Capture::new(settings());
    let control = capture.control();
    let worker = std::thread::spawn(move || {
        let mut backend = Input(move |_: &mut [f32], frames| {
            let (resume, wait) = mpsc::sync_channel(0);
            tx.send(resume).unwrap();
            wait.recv().unwrap();
            frames
        });
        capture.run(&mut backend)
    });
    let resume = rx.recv().unwrap();
    assert!(matches!(control.progress(), Progress::Recording { .. }));
    control.stop();
    assert_eq!(control.progress(), Progress::Stopping);
    drop(rx);
    resume.send(()).unwrap();
    assert!(matches!(
        worker.join().unwrap(),
        Err(CaptureError::Cancelled)
    ));
    assert_eq!(control.progress(), Progress::Cancelled);
    let next = Capture::new(settings());
    control.stop();
    assert!(next.run(&mut loopback()).is_ok());
}

#[test]
fn stop_during_stream_teardown_keeps_the_completed_recording() {
    #[derive(Clone)]
    struct StopOnDrop(audio_toolkit_measurement::CaptureControl);

    impl Drop for StopOnDrop {
        fn drop(&mut self) {
            self.0.stop();
        }
    }

    let capture = Capture::new(settings());
    let control = capture.control();
    let on_close = StopOnDrop(control.clone());
    // The test backend clones the callback into the stream. Its copy is
    // dropped with the stream before the worker publishes the result.
    let mut backend = Input(move |_: &mut [f32], frames| {
        let _ = &on_close;
        frames
    });
    let recording = capture.run(&mut backend).unwrap();
    assert_eq!(control.progress(), Progress::Recorded);
    assert_eq!(recording.inputs()[0].samples, recording.playback());
}
