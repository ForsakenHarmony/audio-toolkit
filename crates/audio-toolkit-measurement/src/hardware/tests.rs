use crate::{
    devices::Device, CaptureControl, CaptureError, Channel, Progress, SweepCapture,
    SweepCaptureSettings, SweepSettings,
};
use cpal::{InterfaceType, SupportedStreamConfigRange};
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
    for detail in ["host", "missing", "usb", "44100", "1"] {
        assert!(message.contains(detail), "{message}");
    }
}

fn host() -> Host {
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
            interface: InterfaceType::Usb,
            input: Ok(vec![layout(SampleFormat::I32)]),
            output: Ok(vec![layout(SampleFormat::F32)]),
        }],
    )
}

#[derive(Default)]
struct Driver {
    control: Option<CaptureControl>,
    stop_on_start: bool,
    delayed: bool,
    closed: Rc<RefCell<Vec<Progress>>>,
    playback: Option<std::thread::JoinHandle<Vec<f32>>>,
}

struct Handle {
    start: RefCell<Option<Box<dyn FnOnce()>>>,
    closed: Rc<RefCell<Vec<Progress>>>,
    control: CaptureControl,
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
        self.start.borrow_mut().take().unwrap()();
        Ok(())
    }
    fn pause(&self) -> Result<(), cpal::Error> {
        unreachable!()
    }
    fn buffer_size(&self) -> Result<u32, cpal::Error> {
        Ok(256)
    }
    fn now(&self) -> cpal::StreamInstant {
        unreachable!()
    }
}

impl DuplexBackend for Driver {
    type Error = CpalError;
    type Stream = CpalStream;

    fn prepare(
        &mut self,
        config: &DuplexConfig,
        required: RequiredChannels,
    ) -> Result<CpalStream, PrepareError<CpalError>> {
        let control = self.control.clone().unwrap();
        let mut adc = None;
        CpalBackend::default()
            .open(&host(), config, required, |_, layout, format, callbacks| {
                assert_eq!(layout.sample_rate, 300);
                assert_eq!(layout.channels, 2);
                assert_eq!(layout.buffer_size, BufferSize::Fixed(256));
                let start: Box<dyn FnOnce()> = match callbacks {
                    Callbacks::Input(mut input) => {
                        assert_eq!(format, SampleFormat::I32);
                        if self.stop_on_start || self.delayed {
                            let stop = self.stop_on_start.then(|| control.clone());
                            Box::new(move || {
                                if let Some(control) = stop {
                                    control.stop();
                                }
                                input.capture(&[0_i32; 5260], Duration::ZERO);
                            })
                        } else {
                            adc = Some(input);
                            Box::new(|| {})
                        }
                    }
                    Callbacks::Output(_) if self.stop_on_start || self.delayed => Box::new(|| {}),
                    Callbacks::Output(output) => {
                        assert_eq!(format, SampleFormat::F32);
                        let input = adc.take().unwrap();
                        let (send, receive) = std::sync::mpsc::channel();
                        self.playback = Some(std::thread::spawn(move || {
                            receive.recv_timeout(Duration::from_secs(2)).unwrap();
                            loopback(input, output)
                        }));
                        Box::new(move || send.send(()).unwrap())
                    }
                };
                Ok(Handle {
                    start: RefCell::new(Some(start)),
                    closed: self.closed.clone(),
                    control: control.clone(),
                })
            })
            .map_err(PrepareError::Backend)
    }
}

fn loopback(mut input: buffers::Input, mut output: buffers::Output) -> Vec<f32> {
    // The input device starts 32 frames before playback.
    let mut data = vec![99.; 7400];
    input.capture(&[0_i32; 64], Duration::from_secs(8));
    for (i, chunk) in data.chunks_mut(512).enumerate() {
        // Let the coordinator submit the next block before
        // the simulated device consumes the previous one.
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while output.queued_frames() < (3654 - i * 256).min(256) {
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        output.render(chunk, Duration::from_secs(4));
        let native: Vec<_> = chunk
            .iter()
            .skip(1)
            .step_by(2)
            .flat_map(|sample| [i32::MIN, (sample * 2_147_483_648.) as i32])
            .collect();
        for part in native.chunks(374) {
            input.capture(part, Duration::from_secs(9));
        }
    }
    data
}

fn sweep() -> SweepCapture {
    let channel = Channel {
        index: 1,
        description: "Second".into(),
    };
    SweepCapture::new(SweepCaptureSettings {
        stream: DuplexConfig {
            rate_hz: 300,
            ..request()
        },
        output: channel.clone(),
        inputs: vec![channel],
        sweep: SweepSettings {
            tail: Duration::from_millis(3667),
            ..SweepSettings::default()
        },
    })
}

#[test]
fn sweep_keeps_selected_input_and_drains_routed_output_before_close() {
    let job = sweep();
    let mut driver = Driver {
        control: Some(job.control()),
        ..Driver::default()
    };

    let recording = job.run(&mut driver).unwrap();
    let output = driver.playback.unwrap().join().unwrap();

    assert_eq!(*driver.closed.borrow(), [Progress::Finishing; 2]);
    assert_eq!(recording.inputs().len(), 1);
    let samples = &recording.inputs()[0].samples;
    assert_eq!(samples.len(), 2630);
    assert!(samples[..1056].iter().all(|&sample| sample == 0.));
    assert!(samples[1056..]
        .iter()
        .zip(&recording.playback().samples)
        .all(|(input, output)| (input - output).abs() < 1e-8));
    assert!(!recording.inputs()[0].reached_full_scale);
    let streams = recording.streams();
    assert_eq!(streams.input.device_description, "USB interface");
    assert_eq!(streams.input.rate_hz, 300);
    assert_eq!(streams.input.format, "i32");
    assert_eq!(streams.output.buffer_frames, Some(256));
    assert_eq!(
        streams.input.first_sample_time,
        Some(Duration::from_secs(8))
    );
    assert_eq!(
        streams.output.first_sample_time,
        Some(Duration::from_secs(4))
    );
    assert_eq!(streams.minimum_round_trip_frames, Some(1024));
    let mut expected = vec![0.; 7400];
    for (frame, sample) in expected[2048..]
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
fn stop_during_capture_closes_both_streams_without_draining() {
    let job = sweep();
    let mut driver = Driver {
        control: Some(job.control()),
        stop_on_start: true,
        ..Driver::default()
    };

    let result = job.run(&mut driver);

    assert!(matches!(result, Err(CaptureError::Cancelled)));
    assert_eq!(*driver.closed.borrow(), [Progress::Stopping; 2]);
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

    snapshot.devices[0].interface = InterfaceType::Unknown;

    let unverified = rejected(&snapshot, &request());

    assert!(matches!(unverified, Failure::Unverified));

    snapshot.devices.push(host().devices.remove(0));

    let duplicate = rejected(&snapshot, &request());

    assert!(matches!(
        duplicate,
        Failure::Route(RouteError::Device("Input"))
    ));
}

#[test]
fn failed_second_open_releases_input_and_preserves_the_native_cause() {
    let closed = Rc::new(RefCell::new(Vec::new()));
    let control = sweep().control();

    let result = CpalBackend::default().open(&host(), &request(), STEREO, |_, _, _, callbacks| {
        match callbacks {
            Callbacks::Input(_) => Ok(Handle {
                start: RefCell::new(None),
                closed: closed.clone(),
                control: control.clone(),
            }),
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
        delayed: true,
        ..Driver::default()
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
            Ok(Handle {
                start: RefCell::new(None),
                closed: Rc::default(),
                control: control.clone(),
            })
        })
        .unwrap();

    assert_eq!(stream.streams().minimum_round_trip_frames, Some(1103));
}
