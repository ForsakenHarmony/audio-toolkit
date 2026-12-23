use std::{
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, OnceLock,
    },
    time::{Duration, Instant},
};

use rtrb::{Consumer, Producer, RingBuffer};

use super::Failure;
use crate::{CaptureControl, InputBlock, InputSample, Progress};

struct Window {
    input_end: usize,
    stimulus_end: usize,
    output_end: usize,
}

pub(super) struct PlaybackStart {
    pub timestamp: Duration,
    pub captured_frames: usize,
}

pub(super) struct Status {
    pub capture: OnceLock<Duration>,
    pub playback: OnceLock<PlaybackStart>,
    captured: AtomicUsize,
    output_ready: AtomicBool,
    failed: AtomicBool,
    error: OnceLock<Failure>,
    window: OnceLock<Window>,
    rendered: AtomicUsize,
}

impl Status {
    pub fn fail(&self, error: Failure) {
        // Only one callback may initialize the cause. The other callbacks
        // must never wait for it, even on simultaneous driver errors.
        if !self.failed.swap(true, Ordering::AcqRel) {
            let _ = self.error.set(error);
        }
    }
}

pub(super) struct Worker {
    pub status: Arc<Status>,
    input: Consumer<(f32, bool)>,
    output: Producer<f32>,
    control: Option<CaptureControl>,
    pub prefill: usize,
    received: usize,
}

pub(super) struct Input {
    pub status: Arc<Status>,
    channels: usize,
    samples: Producer<(f32, bool)>,
}

pub(super) struct Output {
    pub status: Arc<Status>,
    channels: usize,
    samples: Consumer<f32>,
}

pub(super) fn buffers(inputs: usize, outputs: usize, prefill: usize) -> (Worker, Input, Output) {
    let status = Arc::new(Status {
        capture: OnceLock::new(),
        playback: OnceLock::new(),
        captured: AtomicUsize::new(0),
        output_ready: AtomicBool::new(false),
        failed: AtomicBool::new(false),
        error: OnceLock::new(),
        window: OnceLock::new(),
        rendered: AtomicUsize::new(0),
    });
    let (send, input) = RingBuffer::new(4 * prefill * inputs);
    let (mut output, receive) = RingBuffer::new(4 * prefill * outputs);
    output.write_chunk(prefill * outputs).unwrap().commit_all();

    (
        Worker {
            status: status.clone(),
            input,
            output,
            control: None,
            prefill,
            received: 0,
        },
        Input {
            status: status.clone(),
            channels: inputs,
            samples: send,
        },
        Output {
            status,
            channels: outputs,
            samples: receive,
        },
    )
}

impl Input {
    pub fn capture<T: InputSample>(&mut self, data: &[T], timestamp: Duration) {
        if data.is_empty() || !data.len().is_multiple_of(self.channels) {
            self.status.fail(Failure::ShortTransfer("input"));
            return;
        }
        let mut frames = data.len() / self.channels;
        if let Some(window) = self.status.window.get() {
            // Only completed output callbacks can contribute to this input.
            // Sample progress before doing any work, including on non-final
            // callbacks that might interrupt output conversion.
            let rendered = self.status.rendered.load(Ordering::Acquire);
            let captured = self.status.captured.load(Ordering::Relaxed);
            frames = frames.min(window.input_end - captured);
            if frames == 0 {
                return;
            }

            let end = captured + frames;
            if window.stimulus_end.saturating_sub(rendered) > window.input_end - end {
                self.status.fail(Failure::LatePlayback);
                return;
            }
            self.status.captured.store(end, Ordering::Release);
        }
        let data = &data[..frames * self.channels];
        let Ok(chunk) = self.samples.write_chunk_uninit(data.len()) else {
            self.status.fail(Failure::Overrun);
            return;
        };
        self.status.capture.get_or_init(|| timestamp);
        chunk.fill_from_iter(data.iter().map(|sample| sample.convert()));
    }
}

impl Output {
    #[cfg(test)]
    pub fn queued_frames(&self) -> usize {
        self.samples.slots() / self.channels
    }

    pub fn render<T: cpal::Sample + cpal::FromSample<f32>>(
        &mut self,
        data: &mut [T],
        timestamp: Duration,
    ) {
        self.render_with(data, timestamp, T::from_sample);
    }

    fn render_with<T: cpal::Sample>(
        &mut self,
        data: &mut [T],
        timestamp: Duration,
        mut convert: impl FnMut(f32) -> T,
    ) {
        data.fill(T::EQUILIBRIUM);
        if data.is_empty() || !data.len().is_multiple_of(self.channels) {
            self.status.fail(Failure::ShortTransfer("output"));
            return;
        }
        // Never start the reference timeline before the ADC has supplied audio.
        if self.status.capture.get().is_none() {
            self.status.output_ready.store(true, Ordering::Release);
            return;
        }
        if self.status.failed.load(Ordering::Acquire) {
            return;
        }
        self.status.playback.get_or_init(|| PlaybackStart {
            timestamp,
            captured_frames: self.status.captured.load(Ordering::Acquire),
        });
        let rendered = self.status.rendered.load(Ordering::Relaxed);
        let mut frames = data.len() / self.channels;
        if let Some(window) = self.status.window.get() {
            frames = frames.min(window.output_end - rendered);
        }
        let Ok(chunk) = self.samples.read_chunk(frames * self.channels) else {
            self.status.fail(Failure::Underrun);
            return;
        };
        for (native, value) in data.iter_mut().zip(chunk) {
            *native = convert(value);
        }
        // The input callback may have rejected the remaining playback while
        // this block was being converted. Leave the device silent on failure.
        if self.status.failed.load(Ordering::Acquire) {
            data.fill(T::EQUILIBRIUM);
            return;
        }
        self.status
            .rendered
            .store(rendered + frames, Ordering::Release);
    }
}

impl Worker {
    pub fn configure(&mut self, frames: usize, tail: usize, control: &CaptureControl) {
        self.control = Some(control.clone());
        let _ = self.status.window.set(Window {
            input_end: frames,
            stimulus_end: self.prefill + frames - tail,
            output_end: self.prefill + frames,
        });
    }

    pub fn wait_for_output_start(&self) -> Result<(), Failure> {
        self.wait("output startup", |worker| {
            worker.status.output_ready.load(Ordering::Acquire)
        })
    }

    pub fn send(&mut self, data: &[f32]) -> Result<(), Failure> {
        self.wait("callback error", |_| true)?;
        self.output
            .push_entire_slice(data)
            .map_err(|_| Failure::OutputFull)
    }

    pub fn receive(&mut self, block: &mut InputBlock<'_>) -> Result<(), Failure> {
        self.wait("input", |worker| {
            worker.input.slots() >= block.samples.len()
        })?;
        let chunk = self.input.read_chunk(block.samples.len()).unwrap();
        block.copy_converted(chunk.into_iter());

        self.received += block.samples.len() / block.full_scale.len();
        if let Some(window) = self.status.window.get() {
            if self.received == window.input_end {
                // Only silent tail may still be queued. Keep Stop effective
                // until the coordinator enters Progress::Finishing.
                self.wait("output", |worker| {
                    worker.status.rendered.load(Ordering::Acquire) == window.output_end
                })?;
            }
        }
        Ok(())
    }

    fn wait(&self, direction: &'static str, ready: impl Fn(&Self) -> bool) -> Result<(), Failure> {
        let deadline = Instant::now() + Duration::from_secs(1);
        loop {
            if self
                .control
                .as_ref()
                .is_some_and(|control| control.progress() == Progress::Stopping)
            {
                return Err(Failure::Stopped);
            }
            // The first failing callback can be preempted before publishing
            // the cause. Never report success while it owns the error slot.
            let complete = ready(self);
            if self.status.failed.load(Ordering::Acquire) {
                if let Some(error) = self.status.error.get() {
                    return Err(error.clone());
                }
            } else if complete {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(Failure::Timeout(direction));
            }
            std::thread::sleep(Duration::from_micros(250));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_hits_follow_their_samples_across_callback_and_exchange_boundaries() {
        let (mut worker, mut input, _) = buffers(2, 1, 8);
        input.capture(&[0, i32::MAX - 1, i32::MIN, 0, 0, i32::MAX], Duration::ZERO);
        input.capture(&[i16::MAX, 0], Duration::ZERO);
        let mut samples = [0.; 4];
        let mut flags = [false; 2];
        let mut block = InputBlock::new(&mut samples, &mut flags);

        worker.receive(&mut block).unwrap();

        assert_eq!(block.samples, &[0., 1., -1., 0.]);
        assert_eq!(block.full_scale, &[true, false]);

        worker.receive(&mut block).unwrap();

        assert_eq!(block.samples, &[0., 1., 32_767. / 32_768., 0.]);
        assert_eq!(block.full_scale, &[true, true]);
    }

    #[test]
    fn prefill_and_routed_playback_use_native_silence_and_levels() {
        fn check<T: cpal::Sample + cpal::FromSample<f32> + std::fmt::Debug + PartialEq>(
            expected: [T; 3],
        ) {
            let (mut worker, mut input, mut output) = buffers(1, 1, 2);
            worker.send(&[-0.5, 0., 0.5]).unwrap();
            input.capture(&[0_f32], Duration::ZERO);
            let mut first = [expected[2]; 3];
            let mut last = [expected[2]; 2];

            output.render(&mut first, Duration::ZERO);
            output.render(&mut last, Duration::ZERO);

            worker.send(&[]).unwrap();
            assert_eq!(first, [expected[1], expected[1], expected[0]]);
            assert_eq!(last, [expected[1], expected[2]]);
        }

        check([-64_i8, 0, 64]);
        check([64_u8, 128, 192]);
        check([-16384_i16, 0, 16384]);
        check([16384_u16, 32768, 49152]);
        check([-(1 << 22), 0, 1 << 22].map(cpal::I24::new_unchecked));
        check([1 << 22, 1 << 23, 3 << 22].map(cpal::U24::new_unchecked));
        check([-(1_i32 << 30), 0, 1 << 30]);
        check([1_u32 << 30, 1 << 31, 3 << 30]);
        check([-(1_i64 << 62), 0, 1 << 62]);
        check([1_u64 << 62, 1 << 63, 3 << 62]);
        check([-0.5_f32, 0., 0.5]);
        check([-0.5_f64, 0., 0.5]);
    }

    #[test]
    fn short_callbacks_and_queue_failures_abort_the_exchange() {
        let (mut worker, mut input, _) = buffers(2, 1, 2);
        input.capture(&[0.], Duration::ZERO);

        let short = worker.send(&[0.]);

        assert!(matches!(short, Err(Failure::ShortTransfer("input"))));

        let (mut worker, mut input, _) = buffers(2, 1, 2);
        input.capture(&[0.; 18], Duration::ZERO);

        let overrun = worker.send(&[0.]);

        assert!(matches!(overrun, Err(Failure::Overrun)));

        let (mut worker, mut input, mut output) = buffers(2, 1, 2);
        input.capture(&[0.; 2], Duration::ZERO);
        output.render(&mut [0.; 3], Duration::ZERO);

        let underrun = worker.send(&[0.]);

        assert!(matches!(underrun, Err(Failure::Underrun)));

        let (mut worker, _, _) = buffers(2, 1, 2);

        let full = worker.send(&[0.; 7]);

        assert!(matches!(full, Err(Failure::OutputFull)));
    }

    #[test]
    fn missing_input_cannot_stall_the_worker_forever() {
        let (mut worker, _input, _output) = buffers(1, 1, 2);

        let result = worker.receive(&mut InputBlock::new(&mut [0.], &mut [false]));

        assert!(matches!(result, Err(Failure::Timeout("input"))));
    }

    #[test]
    fn final_output_can_cross_the_end_before_the_last_input_arrives() {
        let (mut worker, mut input, mut output) = buffers(1, 1, 2);
        worker.configure(5, 3, &CaptureControl::new());
        worker.send(&[0.25, 0.5, 0., 0., 0.]).unwrap();
        input.capture(&[0_i16], Duration::ZERO);
        let mut native = [99_f32; 8];

        output.render(&mut native, Duration::ZERO);
        input.capture(&[0_i16; 4], Duration::ZERO);
        let result = worker.receive(&mut InputBlock::new(&mut [0.; 5], &mut [false]));

        result.unwrap();
        assert_eq!(native, [0., 0., 0.25, 0.5, 0., 0., 0., 0.]);
    }

    #[test]
    fn stop_interrupts_the_wait_for_a_stalled_output_tail() {
        let (mut worker, mut input, mut output) = buffers(1, 1, 2);
        let control = CaptureControl::new();
        worker.configure(5, 3, &control);
        worker.send(&[0.25, 0.5, 0., 0., 0.]).unwrap();
        input.capture(&[0_i16], Duration::ZERO);
        output.render(&mut [0_f32; 4], Duration::ZERO);
        input.capture(&[0_i16; 4], Duration::ZERO);

        let waiting = std::thread::spawn(move || {
            worker.receive(&mut InputBlock::new(&mut [0.; 5], &mut [false]))
        });
        // Wait until the worker has consumed all five input samples.
        let deadline = Instant::now() + Duration::from_secs(2);
        while input.samples.slots() != input.samples.buffer().capacity() {
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        control.stop();

        assert!(matches!(waiting.join().unwrap(), Err(Failure::Stopped)));
    }

    #[test]
    fn in_progress_callback_failure_cannot_be_mistaken_for_success() {
        let (mut worker, input, _) = buffers(1, 1, 2);
        // Model a driver callback being preempted after reserving the error slot.
        input.status.failed.store(true, Ordering::Release);
        let publisher = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(5));
            input
                .status
                .error
                .set(Failure::Native(
                    "record input",
                    cpal::ErrorKind::Xrun.into(),
                ))
                .unwrap();
        });

        let result = worker.send(&[0.]);
        publisher.join().unwrap();

        assert!(matches!(result, Err(Failure::Native(_, e)) if e.kind() == cpal::ErrorKind::Xrun));
    }

    #[test]
    fn late_playback_cannot_catch_up_by_requesting_one_large_block() {
        let (mut worker, mut input, mut output) = buffers(1, 1, 2);
        worker.configure(6, 3, &CaptureControl::new());
        worker.send(&[0.5, 0.5, 0.5, 0., 0., 0.]).unwrap();
        input.capture(&[0_i16; 5], Duration::ZERO);
        let mut native = [99_f32; 8];

        output.render(&mut native, Duration::ZERO);
        input.capture(&[0_i16], Duration::ZERO);
        let result = worker.receive(&mut InputBlock::new(&mut [0.; 6], &mut [false]));

        assert!(matches!(result, Err(Failure::LatePlayback)));
        assert_eq!(native, [0.; 8]);
    }

    #[test]
    fn input_advancing_during_output_conversion_cannot_lose_the_sweep() {
        let (mut worker, mut input, mut output) = buffers(1, 1, 2);
        worker.configure(5, 3, &CaptureControl::new());
        worker.send(&[0.25, 0.5, 0., 0., 0.]).unwrap();
        input.capture(&[0_i16], Duration::ZERO);
        let mut native = [99_f32; 4];

        // Simulate preemption before this callback can submit any audio.
        output.render_with(&mut native, Duration::ZERO, |value| {
            if value == 0.25 {
                input.capture(&[0_i16; 3], Duration::ZERO);
            }
            value
        });
        input.capture(&[0_i16], Duration::ZERO);
        output.render(&mut [0_f32; 3], Duration::ZERO);
        let result = worker.receive(&mut InputBlock::new(&mut [0.; 5], &mut [false]));

        assert!(matches!(result, Err(Failure::LatePlayback)));
        assert_eq!(native, [0.; 4]);
    }
}
