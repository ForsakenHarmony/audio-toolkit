mod common;
#[path = "stream/levels.rs"]
mod levels;
#[path = "stream/noise.rs"]
mod noise;
#[path = "common/rates.rs"]
mod rates;

use std::time::Duration;

use audio_toolkit_measurement::{
    AnalysisError, CaptureError, DuplexBackend, DuplexConfig, DuplexInfo, DuplexStream,
    FakeBackend, FakeError, FakeStream, InputBlock, PrepareError, Progress, RequiredChannels,
    SweepAnalysis, SweepCapture,
};
use common::{loopback, settings};

/// Wrap the loopback stream to supply timing, distortion and input errors.
struct Input<F> {
    fake: FakeBackend,
    on_prepare: Box<dyn Fn(&mut DuplexInfo)>,
    process: F,
}

fn input<F: FnMut(&mut InputBlock<'_>, usize) -> Result<usize, FakeError>>(process: F) -> Input<F> {
    Input {
        fake: loopback(),
        on_prepare: Box::new(|_| {}),
        process,
    }
}

struct InputStream<F> {
    inner: FakeStream,
    metadata: DuplexInfo,
    process: F,
}

impl<F: FnMut(&mut InputBlock<'_>, usize) -> Result<usize, FakeError> + Clone> DuplexBackend
    for Input<F>
{
    type Error = FakeError;
    type Stream = InputStream<F>;

    fn prepare(
        &mut self,
        config: &DuplexConfig,
        required: RequiredChannels,
    ) -> Result<Self::Stream, PrepareError<Self::Error>> {
        assert_eq!(
            required,
            RequiredChannels {
                highest_input: 1,
                highest_output: 2
            }
        );

        let inner = self.fake.prepare(config, required)?;
        let mut metadata = inner.streams().clone();
        metadata.input.first_sample_time = Some(Duration::from_secs(3));
        metadata.output.first_sample_time = Some(Duration::from_secs(4));
        (self.on_prepare)(&mut metadata);

        Ok(InputStream {
            inner,
            metadata,
            process: self.process.clone(),
        })
    }
}

impl<F: FnMut(&mut InputBlock<'_>, usize) -> Result<usize, FakeError>> DuplexStream
    for InputStream<F>
{
    type Error = FakeError;

    fn streams(&self) -> &DuplexInfo {
        &self.metadata
    }

    fn exchange(
        &mut self,
        output: &[f32],
        input: &mut InputBlock<'_>,
    ) -> Result<usize, Self::Error> {
        let frames = self.inner.exchange(output, input)?;
        (self.process)(input, frames)
    }
}

#[test]
fn distortion_does_not_wrap_into_a_late_reflection() {
    let mut request = settings();
    request.sweep.tail = Duration::from_millis(250);

    let mut nonlinear = input(|block, frames| {
        // Add a second harmonic at one percent of the stimulus amplitude.
        let amplitude = 0.03162278;
        for x in block.samples.iter_mut() {
            if *x != 0. {
                *x += 0.01 * amplitude * (1. - 2. * (*x / amplitude).powi(2));
            }
        }

        block.check_float_samples();
        Ok(frames)
    });

    let source = SweepCapture::new(request).run(&mut nonlinear).unwrap();
    let result = SweepAnalysis::new(1).analyze(&source).unwrap();

    let late = result
        .impulse()
        .iter()
        .filter(|p| p.seconds > 0.01)
        .map(|p| p.relative_amplitude.abs())
        .fold(0., f32::max);
    assert!(late < 0.001, "unexpected late peak {late}");

    let sweep = source.playback().sweep;
    assert_eq!(result.impulse().len(), sweep.tail_frames() + 1);
}

#[test]
fn incomplete_input_never_becomes_a_recording() {
    let mut short = input(|_, frames| Ok(frames - 1));
    let job = SweepCapture::new(settings());
    let control = job.control();

    let result = job.run(&mut short);

    assert_eq!(control.progress(), Progress::Failed);
    assert!(matches!(
        result,
        Err(CaptureError::FrameCount { actual, expected }) if actual + 1 == expected
    ));
}

#[test]
fn non_finite_input_survives_failed_analysis() {
    let mut invalid = input(|block, frames| {
        block.samples[1] = f32::NAN;
        block.check_float_samples();
        Ok(frames)
    });

    let source = SweepCapture::new(settings()).run(&mut invalid).unwrap();

    assert!(matches!(
        SweepAnalysis::new(1).analyze(&source),
        Err(AnalysisError::NonFinite)
    ));
    assert!(source.inputs()[0].samples[0].is_nan());
}

#[test]
fn retained_input_identifies_the_channel_and_stream_timing() {
    let mut timed = input(|_, frames| Ok(frames));
    timed.on_prepare =
        Box::new(|streams| streams.input.device_description = "USB interface".into());

    let mut request = settings();
    request.inputs[0].description = "Line in".into();

    let source = SweepCapture::new(request.clone()).run(&mut timed).unwrap();

    let [input] = source.inputs() else {
        panic!("expected one input")
    };

    assert_eq!(source.config().input_device, "in");
    assert_eq!(source.streams().input.device_description, "USB interface");
    assert_eq!(input.channel, request.inputs[0]);
    assert_eq!(input.samples, source.playback().samples);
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
    let capture = SweepCapture::new(settings());
    let control = capture.control();

    let worker = std::thread::spawn(move || {
        let mut backend = input(move |_, frames| {
            let (resume, wait) = mpsc::sync_channel(0);
            tx.send(resume).unwrap();
            wait.recv().unwrap();
            Ok(frames)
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

    let next = SweepCapture::new(settings());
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

    let capture = SweepCapture::new(settings());
    let control = capture.control();
    let on_close = StopOnDrop(control.clone());

    // The test backend clones the callback into the stream. Its copy is
    // dropped with the stream before the worker publishes the result.
    let mut backend = input(move |_, frames| {
        let _ = &on_close;
        Ok(frames)
    });

    let recording = capture.run(&mut backend).unwrap();

    assert_eq!(control.progress(), Progress::Recorded);
    assert_eq!(recording.inputs()[0].samples, recording.playback().samples);
}

#[test]
fn known_minimum_latency_must_fit_the_tail_before_playback() {
    let mut backend = input(|_, _| panic!("must reject before playback"));
    backend.on_prepare = Box::new(|streams| streams.minimum_round_trip_frames = Some(24_001));

    assert!(matches!(
        SweepCapture::new(settings()).run(&mut backend),
        Err(CaptureError::TailTooShort {
            tail: 24_000,
            minimum: 24_001
        })
    ));

    for minimum in [Some(24_000), None] {
        let mut backend = input(|_, frames| Ok(frames));
        backend.on_prepare = Box::new(move |streams| streams.minimum_round_trip_frames = minimum);

        let recording = SweepCapture::new(settings()).run(&mut backend).unwrap();
        assert_eq!(recording.streams().minimum_round_trip_frames, minimum);
    }
}

#[test]
fn stop_during_preparation_prevents_the_first_exchange() {
    let job = SweepCapture::new(settings());
    let control = job.control();
    let stop = control.clone();

    let mut backend = input(|_, _| panic!("cancelled before playback"));
    backend.on_prepare = Box::new(move |_| {
        assert_eq!(stop.progress(), Progress::Preparing);
        stop.stop();
    });

    assert!(matches!(
        job.run(&mut backend),
        Err(CaptureError::Cancelled)
    ));
    assert_eq!(control.progress(), Progress::Cancelled);
}

#[test]
fn a_backend_error_discards_partial_input_and_allows_retry() {
    use std::{cell::Cell, rc::Rc};

    let blocks = Rc::new(Cell::new(0));
    let mut backend = input(move |_, frames| {
        blocks.set(blocks.get() + 1);
        if blocks.get() == 2 {
            return Err(FakeError::BlockSize);
        }
        Ok(frames)
    });

    let job = SweepCapture::new(settings());
    let control = job.control();

    assert!(matches!(
        job.run(&mut backend),
        Err(CaptureError::Backend(FakeError::BlockSize))
    ));
    assert_eq!(control.progress(), Progress::Failed);

    let next = SweepCapture::new(settings()).run(&mut backend).unwrap();
    assert_eq!(next.inputs()[0].samples, next.playback().samples);
    assert_eq!(control.progress(), Progress::Failed);
}

#[test]
fn positive_pcm_full_scale_survives_conversion_and_later_quiet_blocks() {
    let mut pcm = Vec::<i16>::new();
    let mut backend = input(move |block, frames| {
        let first = pcm.is_empty();
        pcm.resize(block.samples.len(), 0);
        pcm[1] = if first { i16::MAX } else { 0 };
        block.copy_from(&pcm);
        Ok(frames)
    });
    backend.on_prepare = Box::new(|streams| streams.input.format = "i16".into());

    let recording = SweepCapture::new(settings()).run(&mut backend).unwrap();

    let input = &recording.inputs()[0];
    assert_eq!(input.samples[0], 32_767.0 / 32_768.0);
    assert!(input.samples[1..].iter().all(|&sample| sample == 0.0));
    assert!(input.reached_full_scale);
}

#[test]
fn samples_at_the_end_cannot_establish_truncation_without_backend_evidence() {
    // This wrapper, like hardware, has no way to report pending acoustic arrivals.
    let mut backend = input(|_, frames| Ok(frames));
    backend.fake.connections[0].delay_frames = 481;
    let mut request = settings();
    request.sweep.tail = Duration::from_millis(10);

    let recording = SweepCapture::new(request).run(&mut backend).unwrap();

    let input = &recording.inputs()[0];
    assert_ne!(*input.samples.last().unwrap(), 0.);
    assert!(!input.truncated);

    let result = SweepAnalysis::new(1).analyze(&recording).unwrap();

    // The true unit peak lies one frame beyond the reported interval.
    let peak = result.impulse_peak().unwrap();
    assert!(peak.seconds <= 0.010);
    assert!(peak.relative_amplitude.abs() < 0.5);
}
