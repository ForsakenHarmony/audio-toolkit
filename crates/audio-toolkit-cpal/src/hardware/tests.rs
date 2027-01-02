use crate::{devices::Device, sample::InputSample};
use audio_toolkit_measurement::{
    CaptureControl, CaptureError, Channel, Progress, SweepCapture, SweepCaptureSettings,
    SweepSettings,
};
use cpal::{DeviceDirection, InterfaceType, SupportedBufferSize, SupportedStreamConfigRange};
use std::{cell::RefCell, rc::Rc, time::Duration};

use super::*;

const STEREO: RequiredChannels = RequiredChannels {
    highest_input: 1,
    highest_output: 1,
};

fn request() -> DuplexConfig {
    DuplexConfig {
        host: "CoreAudio".into(),
        input_device: "usb".into(),
        output_device: "usb".into(),
        rate_hz: 44_100,
    }
}

#[test]
fn unavailable_host_fails_without_falling_back_to_default() {
    let mut config = request();
    config.host = "missing".into();

    let Err(PrepareError::Backend(error)) = CpalBackend::default().prepare(&config, STEREO) else {
        panic!("missing host should fail");
    };

    let message = error.to_string();
    for detail in ["host", "missing", "usb", "44100", "channel 2"] {
        assert!(message.contains(detail), "{message}");
    }
}

fn host() -> Host {
    host_with_input(SampleFormat::I32)
}

fn host_with_input(format: SampleFormat) -> Host {
    let layout = |format| {
        SupportedStreamConfigRange::new(
            2,
            300,
            110_250,
            SupportedBufferSize::Range { min: 32, max: 512 },
            format,
        )
    };
    Host::new(
        "CoreAudio",
        vec![Device {
            id: "usb".into(),
            name: "USB interface".into(),
            pipewire: None,
            alsa: None,
            wasapi: None,
            interface: InterfaceType::Unknown,
            input: Ok(vec![layout(format)]),
            output: Ok(vec![layout(SampleFormat::F32)]),
        }],
    )
}

const RATE: u32 = 1_000;
const FRAMES: usize = 6_200; // 100 ms lead-in, five seconds, 1100 ms tail.
const PREFILL: usize = 1_024;
const INPUT_START_FRAMES: usize = 32;
const DEVICE_DELAY: usize = 10;
const MINIMUM_DELAY: usize = PREFILL + INPUT_START_FRAMES;
const EXPECTED_DELAY: usize = MINIMUM_DELAY + DEVICE_DELAY;
const OUTPUT_FRAMES: usize = PREFILL + FRAMES;
const OUTPUT_SAMPLES: usize = OUTPUT_FRAMES.div_ceil(256) * 256 * 2;

#[derive(Default, Clone, Copy)]
enum Scenario {
    #[default]
    Loopback,
    StopDuringDrain,
    Stop,
    LatePlayback,
    StartFailure,
    DescriptionFailed(&'static str),
    InputLostDuringOpen,
    InputLostDuringVerification,
    BufferQueryFailed(DeviceDirection),
    StreamLost(DeviceDirection, cpal::ErrorKind),
}

#[derive(Default)]
struct Driver<T> {
    last_sample: Option<T>,
    control: Option<CaptureControl>,
    scenario: Scenario,
    closed: Rc<RefCell<Vec<Progress>>>,
    playback: Rc<RefCell<Option<std::thread::JoinHandle<Vec<f32>>>>>,
}

struct Handle {
    start: RefCell<Option<Box<dyn FnOnce()>>>,
    buffer_size: Box<dyn Fn() -> Result<u32, cpal::Error>>,
    closed: Rc<RefCell<Vec<Progress>>>,
    control: CaptureControl,
}

impl Handle {
    fn idle(closed: Rc<RefCell<Vec<Progress>>>, control: CaptureControl) -> Self {
        Self {
            start: RefCell::new(None),
            buffer_size: Box::new(|| Ok(256)),
            closed,
            control,
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        self.closed.borrow_mut().push(self.control.progress());
        if self.control.progress() == Progress::Finishing {
            self.control.stop();
        }
    }
}

impl StreamTrait for Handle {
    fn play(&self) -> Result<(), cpal::Error> {
        let start = self
            .start
            .borrow_mut()
            .take()
            .ok_or(cpal::ErrorKind::DeviceNotAvailable)?;
        start();
        Ok(())
    }
    fn pause(&self) -> Result<(), cpal::Error> {
        unreachable!()
    }
    fn buffer_size(&self) -> Result<u32, cpal::Error> {
        (self.buffer_size)()
    }
    fn now(&self) -> cpal::StreamInstant {
        unreachable!()
    }
}

impl<T> DuplexBackend for Driver<T>
where
    T: InputSample + cpal::SizedSample + cpal::FromSample<f32> + Send + 'static,
{
    type Error = CpalError;
    type Stream = CpalStream;

    fn prepare(
        &mut self,
        config: &DuplexConfig,
        required: RequiredChannels,
    ) -> Result<CpalStream, PrepareError<CpalError>> {
        let control = self.control.clone().unwrap();
        if let Scenario::DescriptionFailed(id) = self.scenario {
            let error = cpal::ErrorKind::DeviceNotAvailable.into();
            return Err(PrepareError::Backend(CpalError {
                configuration: describe_request(config, required),
                failure: native::description_error(config, id, error),
            }));
        }
        let ready = Rc::new(RefCell::new(None));
        let mut disconnect_input = None;
        let (host, backend) = if config.host == "PipeWire" {
            let host = pipewire_host();
            let route = host.route("source", "sink", RATE, STEREO).unwrap();
            (host, CpalBackend::with_route(route))
        } else {
            (host_with_input(T::FORMAT), CpalBackend::default())
        };
        backend
            .open(&host, config, required, |_, layout, format, callbacks| {
                assert_eq!(layout.sample_rate, RATE);
                assert_eq!(layout.channels, 2);
                assert_eq!(layout.buffer_size, BufferSize::Fixed(256));
                let ready = ready.clone();
                let idle = || Handle::idle(self.closed.clone(), control.clone());
                if matches!(
                    (&callbacks, self.scenario),
                    (
                        Callbacks::Input(_),
                        Scenario::BufferQueryFailed(DeviceDirection::Input)
                    ) | (
                        Callbacks::Output(_),
                        Scenario::BufferQueryFailed(DeviceDirection::Output)
                    )
                ) {
                    let mut handle = idle();
                    handle.buffer_size =
                        Box::new(|| Err(cpal::ErrorKind::DeviceNotAvailable.into()));
                    return Ok(handle);
                }
                let start: Box<dyn FnOnce()> = match callbacks {
                    Callbacks::Input(mut input) => {
                        assert_eq!(format, T::FORMAT);
                        let last_sample = self.last_sample;
                        let scenario = self.scenario;
                        let playback = self.playback.clone();
                        let control = control.clone();
                        if matches!(scenario, Scenario::InputLostDuringOpen) {
                            disconnect_input = Some(input.error_callback());
                        }
                        if matches!(scenario, Scenario::StartFailure) {
                            return Ok(idle());
                        }
                        if matches!(scenario, Scenario::InputLostDuringVerification) {
                            let disconnect = input.error_callback();
                            let mut handle = idle();
                            handle.buffer_size = Box::new(move || {
                                disconnect(cpal::ErrorKind::DeviceNotAvailable.into());
                                Ok(512)
                            });
                            return Ok(handle);
                        }
                        Box::new(move || {
                            let output = ready
                                .borrow_mut()
                                .take()
                                .expect("output must start before capture");
                            match scenario {
                                Scenario::Loopback
                                | Scenario::StopDuringDrain
                                | Scenario::StreamLost(..) => {
                                    *playback.borrow_mut() = Some(std::thread::spawn(move || {
                                        loopback(input, output, last_sample, control, scenario)
                                    }));
                                }
                                Scenario::Stop => control.stop(),
                                Scenario::LatePlayback => {
                                    input.capture(&[T::EQUILIBRIUM; FRAMES * 2], input_at(0))
                                }
                                Scenario::StartFailure
                                | Scenario::DescriptionFailed(_)
                                | Scenario::InputLostDuringOpen
                                | Scenario::BufferQueryFailed(_)
                                | Scenario::InputLostDuringVerification => {
                                    unreachable!()
                                }
                            }
                        })
                    }
                    Callbacks::Output(mut output) => {
                        if let Some(disconnect) = disconnect_input.take() {
                            disconnect(cpal::ErrorKind::DeviceNotAvailable.into());
                            return Err(Failure::Native(
                                "open output",
                                cpal::ErrorKind::DeviceBusy.into(),
                            ));
                        }
                        assert_eq!(format, SampleFormat::F32);
                        Box::new(move || {
                            // A long startup cannot consume prefill or the sweep.
                            for _ in 0..20 {
                                let mut silence = [99_f32; 512];
                                output.render(&mut silence, output_at(0));
                                assert_eq!(silence, [0.; 512]);
                            }
                            *ready.borrow_mut() = Some(output);
                        })
                    }
                };
                let handle = idle();
                handle.start.replace(Some(start));
                Ok(handle)
            })
            .map_err(PrepareError::Backend)
    }
}

pub(super) fn input_at(ms: u64) -> cpal::InputStreamTimestamp {
    let capture = cpal::StreamInstant::ZERO + Duration::from_millis(ms);
    cpal::InputStreamTimestamp {
        callback: capture,
        capture,
    }
}

pub(super) fn output_at(ms: u64) -> cpal::OutputStreamTimestamp {
    let playback = cpal::StreamInstant::ZERO + Duration::from_millis(ms);
    cpal::OutputStreamTimestamp {
        callback: playback,
        playback,
    }
}

fn loopback<T: InputSample + cpal::Sample + cpal::FromSample<f32>>(
    mut input: buffers::Input,
    mut output: buffers::Output,
    last_sample: Option<T>,
    control: CaptureControl,
    scenario: Scenario,
) -> Vec<f32> {
    // At 1 kHz each frame is one millisecond. The DAC holds another ten frames.
    let mut data = vec![99.; OUTPUT_SAMPLES];
    input.capture(&[T::EQUILIBRIUM; INPUT_START_FRAMES * 2], input_at(8000));
    let mut captured = INPUT_START_FRAMES;
    for (i, chunk) in data.chunks_mut(512).enumerate() {
        // Let the coordinator submit the next block before
        // the simulated device consumes the previous one.
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while output.queued_frames() < (OUTPUT_FRAMES - i * 256).min(256) {
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        let callback = input_at(8000 + captured as u64);
        let mut time = output_at(8000 + (INPUT_START_FRAMES + DEVICE_DELAY + i * 256) as u64);
        time.callback = callback.callback;
        output.render(chunk, time);
        if i == 0 {
            input.capture(&[T::EQUILIBRIUM; DEVICE_DELAY * 2], callback);
            captured += DEVICE_DELAY;
        }
        let mut native: Vec<_> = chunk
            .iter()
            .skip(1)
            .step_by(2)
            .flat_map(|&sample| [T::from_sample(-1_f32), T::from_sample(sample)])
            .collect();
        if let Some(sample) = last_sample {
            if (captured..captured + native.len() / 2).contains(&(FRAMES - 1)) {
                native[(FRAMES - captured) * 2 - 1] = sample;
            }
        }
        for part in native.chunks(374) {
            input.capture(part, input_at(8000 + captured as u64));
            captured += part.len() / 2;
        }
        if let Scenario::StreamLost(direction, kind) = scenario {
            if chunk.iter().any(|sample| *sample != 0.) {
                match direction {
                    DeviceDirection::Input => input.error_callback()(kind.into()),
                    DeviceDirection::Output => output.error_callback()(kind.into()),
                    _ => unreachable!(),
                }
                break;
            }
        }
        if matches!(scenario, Scenario::StopDuringDrain) && captured >= FRAMES {
            // Stall the DAC with silence still queued until the last input is visible.
            while matches!(control.progress(), Progress::Recording { frames, total } if frames < total)
            {
                assert!(std::time::Instant::now() < deadline);
                std::thread::yield_now();
            }
            control.stop();
            break;
        }
    }
    data
}

pub(super) fn sweep() -> SweepCapture {
    sweep_on(DuplexConfig {
        rate_hz: RATE,
        ..request()
    })
}

fn sweep_on(stream: DuplexConfig) -> SweepCapture {
    let channel = Channel {
        index: 1,
        description: "Second".into(),
    };
    SweepCapture::new(SweepCaptureSettings {
        stream,
        output: channel.clone(),
        inputs: vec![channel],
        sweep: SweepSettings {
            tail: Duration::from_millis(1100),
            ..SweepSettings::default()
        },
    })
}

#[test]
fn sweep_keeps_selected_input_and_drains_routed_output_before_close() {
    let route = pipewire_host()
        .route("source", "sink", RATE, STEREO)
        .unwrap();
    let job = sweep_on(route.config.clone());
    let mut driver = Driver {
        control: Some(job.control()),
        ..Driver::<i32>::default()
    };

    let recording = job.run(&mut driver).unwrap();
    let output = driver.playback.borrow_mut().take().unwrap().join().unwrap();

    assert_eq!(*driver.closed.borrow(), [Progress::Finishing; 2]);
    assert_eq!(recording.config(), &route.config);
    assert_eq!(recording.inputs().len(), 1);
    assert_eq!(recording.inputs()[0].channel.index, 1);
    assert_eq!(recording.playback().output.index, 1);
    assert_eq!(recording.playback().samples.len(), FRAMES);
    let samples = &recording.inputs()[0].samples;
    assert_eq!(samples.len(), FRAMES);
    assert!(samples[..EXPECTED_DELAY].iter().all(|&sample| sample == 0.));
    assert!(samples[EXPECTED_DELAY..]
        .iter()
        .zip(&recording.playback().samples)
        .all(|(input, output)| (input - output).abs() < 1e-8));
    assert!(!recording.inputs()[0].reached_full_scale);
    let streams = recording.streams();
    assert_eq!(streams.input.device_description, "USB interface");
    assert_eq!(streams.input.rate_hz, RATE);
    assert_eq!(streams.input.format, "i32");
    assert_eq!(streams.output.buffer_frames, Some(256));
    assert_eq!(
        streams.input.first_sample_time,
        Some(Duration::from_secs(8))
    );
    assert_eq!(
        streams.output.first_sample_time,
        Some(Duration::from_millis(8042))
    );
    assert_eq!(
        streams.minimum_round_trip_frames,
        Some(MINIMUM_DELAY as u64)
    );
    let mut expected = vec![0.; OUTPUT_SAMPLES];
    for (frame, sample) in expected[2 * PREFILL..]
        .as_chunks_mut::<2>()
        .0
        .iter_mut()
        .zip(&recording.playback().samples)
    {
        frame[1] = *sample;
    }
    assert!(output == expected);
}

#[test]
fn progress_keeps_native_flags_on_the_last_frame_of_the_selected_input() {
    fn check<T>(sample: T, expected: f32, hit: bool)
    where
        T: InputSample + cpal::SizedSample + cpal::FromSample<f32> + Default + Send + 'static,
    {
        let job = sweep();
        let control = job.control();
        assert_eq!(control.snapshot().inputs[0].full_scale_blocks, 0);
        let mut driver = Driver {
            control: Some(control.clone()),
            last_sample: Some(sample),
            ..Driver::default()
        };

        let recording = job.run(&mut driver).unwrap();
        driver.playback.borrow_mut().take().unwrap().join().unwrap();
        let update = control.snapshot();

        // The unused input is at negative full scale throughout loopback.
        assert_eq!(update.inputs.len(), 1);
        assert_eq!(update.inputs[0].peak.amplitude(), expected.abs());
        assert_eq!(update.inputs[0].full_scale_blocks, usize::from(hit));
        if expected.abs() < 1. {
            assert!(update.inputs[0].peak.dbfs() < 0.);
        }
        assert_eq!(recording.inputs()[0].reached_full_scale, hit);
        assert_eq!(*recording.inputs()[0].samples.last().unwrap(), expected);
    }

    for (sample, expected, hit) in [
        (i16::MIN, -1., true),
        (i16::MIN + 1, -32767. / 32768., false),
        (i16::MAX - 1, 32766. / 32768., false),
        (i16::MAX, 32767. / 32768., true),
    ] {
        check(sample, expected, hit);
        check((i32::from(sample) + 32768) as u16, expected, hit);
    }
    for (sample, hit) in [
        (i32::MIN, true),
        (i32::MIN + 1, false),
        (i32::MAX - 1, false),
        (i32::MAX, true),
    ] {
        check(sample, sample.signum() as f32, hit);
    }
    for sign in [-1., 1.] {
        for (magnitude, hit) in [(1_f32.next_down(), false), (1., true), (1.25, true)] {
            let sample = sign * magnitude;
            check(sample, sample, hit);
        }
    }
}

#[test]
fn stop_during_output_drain_keeps_the_final_input_hit_but_discards_the_recording() {
    let job = sweep();
    let control = job.control();
    let mut driver = Driver {
        control: Some(control.clone()),
        scenario: Scenario::StopDuringDrain,
        last_sample: Some(i16::MAX),
        ..Driver::default()
    };

    let result = job.run(&mut driver);
    driver.playback.borrow_mut().take().unwrap().join().unwrap();
    let update = control.snapshot();

    assert!(matches!(result, Err(CaptureError::Cancelled)));
    assert_eq!(*driver.closed.borrow(), [Progress::Stopping; 2]);
    assert_eq!(update.progress, Progress::Cancelled);
    assert_eq!(update.inputs[0].full_scale_blocks, 1);
    assert_eq!(update.inputs[0].peak.amplitude(), 32767. / 32768.);
}

#[test]
fn stop_during_capture_closes_both_streams_without_draining() {
    let job = sweep();
    let mut driver = Driver {
        control: Some(job.control()),
        scenario: Scenario::Stop,
        ..Driver::<i32>::default()
    };

    let result = job.run(&mut driver);

    assert!(matches!(result, Err(CaptureError::Cancelled)));
    assert_eq!(*driver.closed.borrow(), [Progress::Stopping; 2]);
}

#[test]
fn disconnect_or_stream_invalidation_discards_partial_input_and_closes_both_streams() {
    for (direction, kind, operation, reason) in [
        (
            DeviceDirection::Input,
            cpal::ErrorKind::DeviceNotAvailable,
            "record input",
            "Input device unavailable",
        ),
        (
            DeviceDirection::Output,
            cpal::ErrorKind::StreamInvalidated,
            "play output",
            "Output stream invalidated",
        ),
        (
            DeviceDirection::Input,
            cpal::ErrorKind::UnsupportedConfig,
            "record input",
            "Input setup unsupported",
        ),
        (
            DeviceDirection::Output,
            cpal::ErrorKind::HostUnavailable,
            "play output",
            "Audio host unavailable",
        ),
    ] {
        let route = pipewire_host()
            .route("source", "sink", RATE, STEREO)
            .unwrap();
        let job = sweep_on(route.config);
        let mut driver = Driver {
            control: Some(job.control()),
            scenario: Scenario::StreamLost(direction, kind),
            ..Driver::<i32>::default()
        };

        let result = job.run(&mut driver);
        driver.playback.borrow_mut().take().unwrap().join().unwrap();

        let Err(CaptureError::Backend(error)) = result else {
            panic!("expected a stream failure");
        };
        assert_eq!(error.failure.summary(), reason);
        assert!(matches!(error.failure, Failure::Native(failed, error)
            if failed == operation && error.kind() == kind));
        assert_eq!(driver.closed.borrow().len(), 2);
    }
}

#[test]
fn rechecks_the_route_before_opening_either_stream() {
    let backend = CpalBackend::default();
    let mut snapshot = host();
    let mut config = request();
    let rejected = |host: &Host, config: &DuplexConfig| match backend.open(
        host,
        config,
        STEREO,
        |_, _, _, _| -> Result<Handle, _> { panic!("opened incompatible device") },
    ) {
        Err(error) => error.failure,
        Ok(_) => panic!("incompatible route succeeded"),
    };

    config.rate_hz = 192_000;

    let rate = rejected(&snapshot, &config);

    assert!(matches!(
        rate,
        Failure::Route(RouteError::Rate("Input", 192_000))
    ));

    let mut pipewire = host();
    pipewire.name = "PipeWire".into();
    let config = DuplexConfig {
        host: pipewire.name.clone(),
        ..request()
    };

    assert!(matches!(
        rejected(&pipewire, &config),
        Failure::Route(RouteError::UnverifiedPipeWire)
    ));

    snapshot.devices.push(host().devices.remove(0));

    let duplicate = rejected(&snapshot, &request());

    assert!(matches!(
        duplicate,
        Failure::Route(RouteError::Device("Input"))
    ));
}

#[test]
fn a_negotiated_period_mismatch_releases_both_streams_before_start() {
    let mut snapshot = host();
    snapshot.devices[0].output = Ok(vec![SupportedStreamConfigRange::new(
        2,
        44_100,
        44_100,
        SupportedBufferSize::Range { min: 512, max: 512 },
        SampleFormat::F32,
    )]);
    let closed = Rc::new(RefCell::new(Vec::new()));
    let control = sweep().control();

    // The test driver reports 256 frames even though output requires 512.
    let result = CpalBackend::default().open(&snapshot, &request(), STEREO, |_, _, _, _| {
        Ok(Handle::idle(closed.clone(), control.clone()))
    });

    let Err(error) = result else {
        panic!("accepted a different output period")
    };
    assert!(matches!(error.failure, Failure::Buffer("output", 256)));
    assert!(error.configuration.contains("512 frames"));
    assert_eq!(*closed.borrow(), [Progress::Ready; 2]);
}

#[test]
fn losing_a_device_during_description_identifies_its_role_in_the_route() {
    let separate = pipewire_host()
        .route("source", "sink", RATE, STEREO)
        .unwrap()
        .config;
    let shared = DuplexConfig {
        rate_hz: RATE,
        ..request()
    };
    for (config, id, operation, reason) in [
        (
            separate.clone(),
            "source",
            "describe input device",
            "Input device unavailable",
        ),
        (
            separate,
            "sink",
            "describe output device",
            "Output device unavailable",
        ),
        (shared, "usb", "describe device", "Audio device unavailable"),
    ] {
        let job = sweep_on(config);
        let mut driver = Driver {
            control: Some(job.control()),
            scenario: Scenario::DescriptionFailed(id),
            ..Driver::<i32>::default()
        };

        let result = job.run(&mut driver);

        let Err(CaptureError::Backend(error)) = result else {
            panic!("expected preparation to fail before opening streams");
        };
        assert_eq!(error.failure.summary(), reason);
        assert!(matches!(error.failure, Failure::Native(name, e)
            if name == operation && e.kind() == cpal::ErrorKind::DeviceNotAvailable));
        assert!(driver.closed.borrow().is_empty());
    }
}

#[test]
fn failed_buffer_queries_identify_the_device_and_close_both_streams() {
    for (direction, operation, reason) in [
        (
            DeviceDirection::Input,
            "query input buffer size",
            "Input device unavailable",
        ),
        (
            DeviceDirection::Output,
            "query output buffer size",
            "Output device unavailable",
        ),
    ] {
        let job = sweep();
        let mut driver = Driver {
            control: Some(job.control()),
            scenario: Scenario::BufferQueryFailed(direction),
            ..Driver::<i16>::default()
        };

        let result = job.run(&mut driver);

        let Err(CaptureError::Backend(error)) = result else {
            panic!("buffer query should fail preparation");
        };
        assert!(error.to_string().contains(operation), "{error}");
        assert_eq!(error.failure.summary(), reason);
        assert_eq!(*driver.closed.borrow(), [Progress::Preparing; 2]);
    }
}

#[test]
fn losing_input_during_setup_preserves_the_first_error_and_allows_retry() {
    check_setup_disconnect(Scenario::InputLostDuringOpen, 1);
    check_setup_disconnect(Scenario::InputLostDuringVerification, 2);
}

fn check_setup_disconnect(scenario: Scenario, opened: usize) {
    let job = sweep();
    let control = job.control();
    let mut driver = Driver {
        control: Some(control.clone()),
        scenario,
        ..Driver::<i16>::default()
    };

    let result = job.run(&mut driver);

    assert_eq!(control.progress(), Progress::Failed);
    assert_eq!(*driver.closed.borrow(), vec![Progress::Preparing; opened]);
    let Err(CaptureError::Backend(error)) = result else {
        panic!("lost input did not fail preparation")
    };
    assert_eq!(error.failure.summary(), "Input device unavailable");
    assert!(matches!(error.failure, Failure::Native("record input", e)
        if e.kind() == cpal::ErrorKind::DeviceNotAvailable));
    assert!(error.configuration.contains("CoreAudio at 1000 Hz"));

    let retry = sweep();
    let control = retry.control();
    driver.control = Some(control.clone());
    driver.scenario = Scenario::Loopback;
    driver.last_sample = Some(i16::MAX);

    let recording = retry.run(&mut driver).unwrap();
    driver.playback.borrow_mut().take().unwrap().join().unwrap();

    // Both handles request Stop on drop, after the coordinator committed the recording.
    assert_eq!(&driver.closed.borrow()[opened..], &[Progress::Finishing; 2]);
    assert_eq!(control.progress(), Progress::Recorded);
    assert_eq!(recording.inputs()[0].samples.len(), FRAMES);
    assert!(recording.inputs()[0].reached_full_scale);
}

#[test]
fn failed_second_open_releases_input_and_preserves_the_native_cause() {
    let closed = Rc::new(RefCell::new(Vec::new()));
    let control = sweep().control();

    let result = CpalBackend::default().open(&host(), &request(), STEREO, |_, _, _, callbacks| {
        match callbacks {
            Callbacks::Input(_) => Ok(Handle::idle(closed.clone(), control.clone())),
            Callbacks::Output(_) => Err(Failure::Native(
                "open output",
                cpal::ErrorKind::DeviceBusy.into(),
            )),
        }
    });

    assert_eq!(*closed.borrow(), [Progress::Ready]);
    let Err(error) = result else {
        panic!("opened busy output")
    };
    assert!(error.to_string().contains("open output"));
    assert_eq!(error.failure.summary(), "Output device busy");
    assert!(error.configuration.contains("44100"));
    assert!(
        matches!(error.failure, Failure::Native(_, e) if e.kind() == cpal::ErrorKind::DeviceBusy)
    );
}

#[test]
fn acquisition_cannot_succeed_if_the_sweep_has_not_reached_playback() {
    let job = sweep();
    let mut driver = Driver {
        control: Some(job.control()),
        scenario: Scenario::LatePlayback,
        ..Driver::<i32>::default()
    };

    let result = job.run(&mut driver);

    assert!(matches!(
        result,
        Err(CaptureError::Backend(CpalError {
            failure: Failure::LatePlayback,
            ..
        }))
    ));
    assert_eq!(driver.closed.borrow().len(), 2);
}

#[test]
fn prefill_rounds_up_to_cover_ten_milliseconds() {
    let config = DuplexConfig {
        rate_hz: 110_250,
        ..request()
    };
    let control = sweep().control();

    let stream = CpalBackend::default()
        .open(&host(), &config, STEREO, |_, _, _, _| {
            Ok(Handle::idle(Rc::default(), control.clone()))
        })
        .unwrap();

    assert_eq!(stream.streams().minimum_round_trip_frames, Some(1103));
}

#[test]
fn a_changed_core_audio_uid_cannot_authorize_playback() {
    let mut snapshot = host();
    snapshot.devices[0].id = "previous".into();
    let route = snapshot
        .route("previous", "previous", 44_100, STEREO)
        .unwrap();

    let result = CpalBackend::with_route(route).open(
        &host(),
        &request(),
        STEREO,
        |_, _, _, _| -> Result<Handle, _> { panic!("opened another device") },
    );

    assert!(matches!(
        result,
        Err(CpalError {
            failure: Failure::RouteChanged,
            ..
        })
    ));
}

#[test]
fn failed_input_start_releases_both_handles_and_reports_the_driver_error() {
    let job = sweep();
    let mut driver = Driver {
        control: Some(job.control()),
        scenario: Scenario::StartFailure,
        ..Driver::<i32>::default()
    };

    let result = job.run(&mut driver);

    assert_eq!(driver.closed.borrow().len(), 2);
    assert!(matches!(result, Err(CaptureError::Backend(CpalError {
        failure: Failure::Native("start input", e), ..
    })) if e.kind() == cpal::ErrorKind::DeviceNotAvailable));
}

#[test]
fn alsa_rechecks_the_layout_before_opening_streams() {
    let mut snapshot = host();
    snapshot.name = "ALSA".into();
    let id = "hw:CARD=PCH,DEV=0";
    snapshot.devices[0].id = id.into();
    snapshot.devices[0].alsa = Some(Default::default());
    let route = snapshot.route(id, id, 44_100, STEREO).unwrap();
    let config = route.config.clone();
    snapshot.devices[0].output = snapshot.devices[0].input.clone();

    let result = CpalBackend::with_route(route).open(
        &snapshot,
        &config,
        STEREO,
        |_, _, _, _| -> Result<Handle, _> { panic!("opened changed layout") },
    );

    assert!(matches!(
        result,
        Err(CpalError {
            failure: Failure::RouteChanged,
            ..
        })
    ));
}

#[test]
fn wasapi_requires_the_selected_interface_even_if_both_endpoint_ids_survive_reconnection() {
    let original = Host::wasapi_fixture(1);
    let route = original.route("mic", "speakers", 48_000, STEREO).unwrap();
    let config = route.config.clone();
    let backend = CpalBackend::with_route(route);
    let control = sweep().control();

    let selected = backend.open(&original, &config, STEREO, |_, _, _, _| {
        Ok(Handle::idle(Rc::default(), control.clone()))
    });
    assert!(selected.is_ok());
    drop(selected);

    for (backend, host) in [
        (backend, Host::wasapi_fixture(2)),
        (CpalBackend::default(), original),
    ] {
        let result = backend.open(&host, &config, STEREO, |_, _, _, _| -> Result<Handle, _> {
            panic!("opened a stream without the selected route")
        });
        assert!(matches!(
            result,
            Err(CpalError {
                failure: Failure::RouteChanged,
                ..
            })
        ));
    }
}

#[test]
fn wasapi_includes_the_gap_between_input_and_output_callbacks_in_playback_coverage() {
    let host = Host::wasapi_fixture(1);
    let route = host.route("mic", "speakers", 48_000, STEREO).unwrap();
    let config = route.config.clone();
    let control = sweep().control();
    let mut callbacks = Vec::new();
    let mut stream = CpalBackend::with_route(route)
        .open(&host, &config, STEREO, |_, _, _, callback| {
            callbacks.push(callback);
            Ok(Handle::idle(Rc::default(), control.clone()))
        })
        .unwrap();
    let [Callbacks::Input(input), Callbacks::Output(output)] = &mut callbacks[..] else {
        panic!()
    };
    // 1,076 frames after prefill cover 20 ms but not 25 ms at 48 kHz.
    stream.worker.configure(10_000, 2_100, &control);
    let mut adc = input_at(0);
    adc.callback = input_at(10).callback;
    let mut dac = output_at(25);
    dac.callback = output_at(15).callback;

    input.capture(&[0_f32; 960], adc);
    output.render(&mut [0_f32; 512], dac);

    assert!(matches!(
        stream.worker.send(&[]),
        Err(Failure::LatePlayback)
    ));
}

fn pipewire_host() -> Host {
    use crate::devices::PipeWireNode;
    let mut source = host().devices.remove(0);
    source.id = "source".into();
    source.pipewire = PipeWireNode::new(DeviceDirection::Input, "api.alsa.pcm.source", "hw:2,0");
    source.output = Ok(vec![]);
    let mut sink = host().devices.remove(0);
    sink.id = "sink".into();
    sink.pipewire = PipeWireNode::new(DeviceDirection::Duplex, "api.alsa.pcm.sink", "hw:2,1");
    sink.input = Ok(vec![]);
    Host::new("PipeWire", vec![source, sink])
}

#[test]
fn pipewire_requires_a_pinned_route_and_rechecks_the_pcm_before_open() {
    let mut host = pipewire_host();
    let route = host.route("source", "sink", RATE, STEREO).unwrap();
    let config = route.config.clone();
    let reject = |backend: &CpalBackend, host: &Host| {
        let result = backend.open(host, &config, STEREO, |_, _, _, _| -> Result<Handle, _> {
            panic!("opened without confirmation")
        });
        assert!(matches!(
            result,
            Err(CpalError {
                failure: Failure::RouteChanged,
                ..
            })
        ));
    };

    reject(&CpalBackend::default(), &host);
    let backend = CpalBackend::with_route(route);
    let mut replaced = pipewire_host();
    for device in &mut replaced.devices {
        device.interface = InterfaceType::Pci;
    }
    reject(&backend, &replaced);

    let mut reconnected = pipewire_host();
    for device in &mut reconnected.devices {
        device.alsa = Some(Default::default());
    }
    reject(&backend, &reconnected);

    host.devices[1].pipewire =
        crate::devices::PipeWireNode::new(DeviceDirection::Duplex, "api.alsa.pcm.sink", "hw:2,2");

    reject(&backend, &host);
}

#[test]
fn core_audio_can_repeat_a_sweep_when_the_range_changes_but_the_period_still_fits() {
    let mut snapshot = host();
    let route = snapshot.route("usb", "usb", 44_100, STEREO).unwrap();
    let mut with_minimum = |min| {
        snapshot.devices[0].output = Ok(vec![SupportedStreamConfigRange::new(
            2,
            44_100,
            48_000,
            SupportedBufferSize::Range { min, max: 4096 },
            SampleFormat::F32,
        )]);
        snapshot.route("usb", "usb", 44_100, STEREO).unwrap()
    };

    let backend = CpalBackend::with_route(route);

    assert!(backend.verify_route(&with_minimum(14)).is_ok());
    assert!(matches!(
        backend.verify_route(&with_minimum(512)),
        Err(Failure::RouteChanged)
    ));
}

#[test]
fn alsa_rejects_reuse_of_the_same_pcm_id_and_layout_by_another_card() {
    let mut snapshot = host();
    snapshot.name = "ALSA".into();
    let id = "hw:CARD=1,DEV=0";
    snapshot.devices[0].id = id.into();
    snapshot.devices[0].alsa = Some(Default::default());
    let route = snapshot.route(id, id, 44_100, STEREO).unwrap();
    let config = route.config.clone();
    snapshot.devices[0].alsa.as_mut().unwrap().inode += 1;

    let result = CpalBackend::with_route(route).open(
        &snapshot,
        &config,
        STEREO,
        |_, _, _, _| -> Result<Handle, _> { panic!("opened replacement hardware") },
    );

    assert!(matches!(
        result,
        Err(CpalError {
            failure: Failure::RouteChanged,
            ..
        })
    ));
}

#[test]
fn core_audio_must_still_have_the_selected_channels_after_the_rate_switch() {
    let selected = SupportedStreamConfig::new(
        8,
        96_000,
        SupportedBufferSize::Range { min: 32, max: 512 },
        SampleFormat::F32,
    );
    let output = layout(&selected, "USB", "output").unwrap();
    let at_rate = |channels| {
        std::iter::once(SupportedStreamConfigRange::new(
            channels,
            44_100,
            96_000,
            *selected.buffer_size(),
            SampleFormat::F32,
        ))
    };

    assert!(native::core_audio_matches(&output.info, 96_000, at_rate(8)));
    assert!(!native::core_audio_matches(
        &output.info,
        96_000,
        at_rate(4)
    ));
    assert!(!native::core_audio_matches(
        &output.info,
        48_000,
        at_rate(8)
    ));
}
