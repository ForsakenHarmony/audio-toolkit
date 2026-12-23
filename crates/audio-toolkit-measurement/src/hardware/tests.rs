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
            44_100,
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
        self.control.stop();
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
        CpalBackend::default()
            .open(&host(), config, required, |_, layout, format, callbacks| {
                assert_eq!(layout.sample_rate, 300);
                assert_eq!(layout.channels, 2);
                assert_eq!(layout.buffer_size, BufferSize::Fixed(256));
                let start: Box<dyn FnOnce()> = match callbacks {
                    Callbacks::Input(mut input) => {
                        assert_eq!(format, SampleFormat::I32);
                        let stop = self.stop_on_start.then(|| control.clone());
                        Box::new(move || {
                            let native = [i32::MIN, i32::MAX - 1].repeat(2630);
                            for chunk in native.chunks(374) {
                                input.capture(chunk, Duration::from_secs(8));
                            }
                            if let Some(control) = stop {
                                control.stop();
                            }
                        })
                    }
                    Callbacks::Output(_) if self.stop_on_start => Box::new(|| {}),
                    Callbacks::Output(mut output) => {
                        assert_eq!(format, SampleFormat::F32);
                        let (send, receive) = std::sync::mpsc::channel();
                        self.playback = Some(std::thread::spawn(move || {
                            receive.recv_timeout(Duration::from_secs(2)).unwrap();
                            // Emulate a delayed output device. Make the last native
                            // callback larger than the remainder of the sweep.
                            let deadline = std::time::Instant::now() + Duration::from_secs(2);
                            while !output.status.draining() {
                                assert!(std::time::Instant::now() < deadline);
                                std::thread::yield_now();
                            }
                            let mut data = vec![99.; 7400];
                            for chunk in data.chunks_mut(506) {
                                output.render(chunk, Duration::from_secs(4));
                            }
                            data
                        }));
                        Box::new(move || {
                            send.send(()).unwrap();
                        })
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
    assert_eq!(recording.inputs()[0].samples, vec![1.; 2630]);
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

    config.rate_hz = 48_000;
    assert!(matches!(
        rejected(&snapshot, &config),
        Failure::Route(RouteError::Rate("Input", 48_000))
    ));

    snapshot.devices[0].interface = InterfaceType::Unknown;
    assert!(matches!(
        rejected(&snapshot, &request()),
        Failure::Unverified
    ));

    snapshot.devices.push(host().devices.remove(0));
    assert!(matches!(
        rejected(&snapshot, &request()),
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
