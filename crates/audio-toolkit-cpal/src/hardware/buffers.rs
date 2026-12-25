use std::{
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        Arc, OnceLock,
    },
    time::{Duration, Instant},
};

use cpal::{InputStreamTimestamp, OutputStreamTimestamp, StreamInstant};
use rtrb::{Consumer, Producer, RingBuffer};

use super::{operation, Failure};
use crate::sample::InputSample;
use audio_toolkit_measurement::{CaptureControl, InputBlock, Progress};

struct Window {
    input_end: usize,
    stimulus_end: usize,
    output_end: usize,
}

impl Window {
    fn covers_stimulus(&self, input_position: usize, rendered: usize) -> bool {
        rendered >= self.stimulus_end
            || input_position.saturating_add(self.stimulus_end - rendered) <= self.input_end
    }
}

pub(super) struct PlaybackStart {
    pub timestamp: StreamInstant,
    pub captured_frames: usize,
}

struct PlaybackBound {
    timestamp: StreamInstant,
    position: Duration,
}

pub(super) struct Status {
    pub capture: OnceLock<StreamInstant>,
    pub playback: OnceLock<PlaybackStart>,
    rate_hz: u32,
    shared_origin: bool,
    captured: AtomicUsize,
    input_elapsed_ns: AtomicU64,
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
    wait_timeout: Duration,
}

pub(super) struct Input {
    status: Arc<Status>,
    channels: usize,
    samples: Producer<(f32, bool)>,
}

pub(super) struct Output {
    status: Arc<Status>,
    channels: usize,
    samples: Consumer<f32>,
    bound: Option<PlaybackBound>,
}

pub(super) fn buffers(
    inputs: usize,
    outputs: usize,
    prefill: usize,
    rate_hz: u32,
    shared_origin: bool,
) -> (Worker, Input, Output) {
    let status = Arc::new(Status {
        capture: OnceLock::new(),
        playback: OnceLock::new(),
        rate_hz,
        shared_origin,
        captured: AtomicUsize::new(0),
        input_elapsed_ns: AtomicU64::new(0),
        output_ready: AtomicBool::new(false),
        failed: AtomicBool::new(false),
        error: OnceLock::new(),
        window: OnceLock::new(),
        rendered: AtomicUsize::new(0),
    });
    let queue_frames = 4 * prefill;
    let (send, input) = RingBuffer::new(queue_frames * inputs);
    let (mut output, receive) = RingBuffer::new(queue_frames * outputs);
    output.write_chunk(prefill * outputs).unwrap().commit_all();

    // A final drain can span the whole queue. Allow another prefill for
    // callback alignment and scheduling jitter, even at low sample rates.
    let drain = Duration::from_secs_f64((queue_frames + prefill) as f64 / f64::from(rate_hz));

    (
        Worker {
            status: status.clone(),
            input,
            output,
            control: None,
            prefill,
            wait_timeout: Duration::from_secs(1).max(drain),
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
            bound: None,
        },
    )
}

impl Input {
    pub fn error_callback(&self) -> impl Fn(cpal::Error) + Send + 'static {
        let status = self.status.clone();
        move |error| status.fail(Failure::Native(operation::RECORD_INPUT, error))
    }

    pub fn capture<T: InputSample>(&mut self, data: &[T], time: InputStreamTimestamp) {
        if data.is_empty() || !data.len().is_multiple_of(self.channels) {
            self.status.fail(Failure::ShortTransfer("input"));
            return;
        }
        let mut frames = data.len() / self.channels;
        let captured = self.status.captured.load(Ordering::Relaxed);
        if let Some(window) = self.status.window.get() {
            // Only completed output callbacks can contribute to this input.
            // Sample progress before doing any work, including on non-final
            // callbacks that might interrupt output conversion.
            let rendered = self.status.rendered.load(Ordering::Acquire);
            frames = frames.min(window.input_end - captured);
            if frames == 0 {
                return;
            }

            if !window.covers_stimulus(captured + frames, rendered) {
                self.status.fail(Failure::LatePlayback);
                return;
            }
        }
        let data = &data[..frames * self.channels];
        let Ok(chunk) = self.samples.write_chunk_uninit(data.len()) else {
            self.status.fail(Failure::Overrun);
            return;
        };
        if !self.status.shared_origin {
            let first = self.status.capture.get().copied().unwrap_or(time.capture);
            let elapsed = time.callback.duration_since(first).as_nanos();
            self.status.input_elapsed_ns.store(
                u64::try_from(elapsed).unwrap_or(u64::MAX),
                Ordering::Release,
            );
        }
        self.status
            .captured
            .store(captured.saturating_add(frames), Ordering::Release);
        self.status.capture.get_or_init(|| time.capture);
        chunk.fill_from_iter(data.iter().map(|sample| sample.convert()));
    }
}

impl Output {
    pub fn error_callback(&self) -> impl Fn(cpal::Error) + Send + 'static {
        let status = self.status.clone();
        move |error| status.fail(Failure::Native(operation::PLAY_OUTPUT, error))
    }

    fn playback_position(
        &mut self,
        capture: StreamInstant,
        captured: usize,
        time: OutputStreamTimestamp,
    ) -> usize {
        let rate = self.status.rate_hz;
        let predicted = if self.status.shared_origin {
            // CoreAudio host time and WASAPI QPC each span both directions.
            time.playback.duration_since(capture)
        } else {
            self.independent_prediction(captured, time)
        };
        // Each rounded timestamp or delay can contribute half a nanosecond.
        // Two clock readings and two device delays enter a shared-clock
        // prediction. Independent clocks use two readings per direction.
        let rounding_ns = if self.status.shared_origin { 2 } else { 3 };
        let elapsed = predicted.saturating_sub(Duration::from_nanos(rounding_ns));
        let frames = (elapsed.as_nanos() * u128::from(rate)).div_ceil(1_000_000_000);
        captured.max(usize::try_from(frames).unwrap_or(usize::MAX))
    }

    fn independent_prediction(&mut self, captured: usize, time: OutputStreamTimestamp) -> Duration {
        // ALSA stream origins are independent. Compare observations at the
        // callback instant, then include this block's predicted DAC delay.
        let frames = Duration::from_secs_f64(captured as f64 / f64::from(self.status.rate_hz));
        let elapsed = Duration::from_nanos(self.status.input_elapsed_ns.load(Ordering::Acquire));
        let mut position = frames.max(elapsed);
        if let Some(bound) = &self.bound {
            // Keep nanosecond precision. Two predictions that round to the
            // same frame can imply different end times on a later callback.
            let delta = time.callback.duration_since(bound.timestamp);
            position = position.max(bound.position.saturating_add(delta));
        }
        self.bound = Some(PlaybackBound {
            timestamp: time.callback,
            position,
        });
        position.saturating_add(time.playback.duration_since(time.callback))
    }

    #[cfg(test)]
    pub fn queued_frames(&self) -> usize {
        self.samples.slots() / self.channels
    }

    pub fn render<T: cpal::Sample + cpal::FromSample<f32>>(
        &mut self,
        data: &mut [T],
        time: OutputStreamTimestamp,
    ) {
        self.render_with(data, time, T::from_sample);
    }

    fn render_with<T: cpal::Sample>(
        &mut self,
        data: &mut [T],
        time: OutputStreamTimestamp,
        mut convert: impl FnMut(f32) -> T,
    ) {
        data.fill(T::EQUILIBRIUM);
        if data.is_empty() || !data.len().is_multiple_of(self.channels) {
            self.status.fail(Failure::ShortTransfer("output"));
            return;
        }
        // Never start the reference timeline before the ADC has supplied audio.
        let Some(&capture) = self.status.capture.get() else {
            self.status.output_ready.store(true, Ordering::Release);
            return;
        };
        if self.status.failed.load(Ordering::Acquire) {
            return;
        }
        let captured = self.status.captured.load(Ordering::Acquire);
        let position = self.playback_position(capture, captured, time);
        self.status.playback.get_or_init(|| PlaybackStart {
            timestamp: time.playback,
            captured_frames: captured,
        });
        let rendered = self.status.rendered.load(Ordering::Relaxed);
        let mut frames = data.len() / self.channels;
        if let Some(window) = self.status.window.get() {
            // A submitted block can still be queued in the device. Check
            // every prediction through the last block containing stimulus.
            if !window.covers_stimulus(position, rendered) {
                self.status.fail(Failure::LatePlayback);
                return;
            }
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

    // A disconnect callback can fire during setup or startup. Preserve its
    // cause even when the driver call also reports a secondary failure.
    pub fn after_driver_call<T>(&self, result: Result<T, Failure>) -> Result<T, Failure> {
        self.check_callbacks()?;
        result
    }

    fn check_callbacks(&self) -> Result<(), Failure> {
        self.wait("callback error", |_| true)
    }

    pub fn send(&mut self, data: &[f32]) -> Result<(), Failure> {
        self.check_callbacks()?;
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
        Ok(())
    }

    pub fn drain_output(&self) -> Result<(), Failure> {
        let Some(window) = self.status.window.get() else {
            return Ok(());
        };
        self.wait("output", |worker| {
            worker.status.rendered.load(Ordering::Acquire) == window.output_end
        })
    }

    fn wait(&self, direction: &'static str, ready: impl Fn(&Self) -> bool) -> Result<(), Failure> {
        let deadline = Instant::now() + self.wait_timeout;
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
    use crate::hardware::tests::{input_at, output_at, sweep};

    fn buffers(inputs: usize, outputs: usize, prefill: usize) -> (Worker, Input, Output) {
        super::buffers(inputs, outputs, prefill, 48_000, true)
    }

    #[test]
    fn native_hits_follow_their_samples_across_callback_and_exchange_boundaries() {
        let (mut worker, mut input, _) = buffers(2, 1, 8);
        input.capture(&[0, i32::MAX - 1, i32::MIN, 0, 0, i32::MAX], input_at(0));
        input.capture(&[i16::MAX, 0], input_at(0));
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
            input.capture(&[0_f32], input_at(0));
            let mut first = [expected[2]; 3];
            let mut last = [expected[2]; 2];

            output.render(&mut first, output_at(0));
            output.render(&mut last, output_at(0));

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
        input.capture(&[0.], input_at(0));

        let short = worker.send(&[0.]);

        assert!(matches!(short, Err(Failure::ShortTransfer("input"))));

        let (mut worker, mut input, _) = buffers(2, 1, 2);
        input.capture(&[0.; 18], input_at(0));

        let overrun = worker.send(&[0.]);

        assert!(matches!(overrun, Err(Failure::Overrun)));

        let (mut worker, mut input, mut output) = buffers(2, 1, 2);
        input.capture(&[0.; 2], input_at(0));
        output.render(&mut [0.; 3], output_at(0));

        let underrun = worker.send(&[0.]);

        assert!(matches!(underrun, Err(Failure::Underrun)));

        let (mut worker, _, _) = buffers(2, 1, 2);

        let full = worker.send(&[0.; 7]);

        assert!(matches!(full, Err(Failure::OutputFull)));
    }

    #[test]
    fn wait_budget_covers_a_full_queue_at_the_configured_rate() {
        for rate in [8000, 22_050] {
            let period = 8192;
            let (worker, _, _) = super::buffers(1, 1, 2 * period, rate, false);
            let frames = worker.output.buffer().capacity() + period;
            let drain = Duration::from_secs_f64(frames as f64 / f64::from(rate));

            assert!(worker.wait_timeout > drain);
        }

        let (worker, _, _) = buffers(1, 1, 1024);
        assert_eq!(worker.wait_timeout, Duration::from_secs(1));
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
        worker.configure(5, 3, &sweep().control());
        worker.send(&[0.25, 0.5, 0., 0., 0.]).unwrap();
        input.capture(&[0_i16], input_at(0));
        let mut native = [99_f32; 8];

        output.render(&mut native, output_at(0));
        input.capture(&[0_i16; 4], input_at(0));
        let result = worker.receive(&mut InputBlock::new(&mut [0.; 5], &mut [false]));

        result.unwrap();
        worker.drain_output().unwrap();
        assert_eq!(native, [0., 0., 0.25, 0.5, 0., 0., 0., 0.]);
    }

    #[test]
    fn stop_interrupts_the_wait_for_a_stalled_output_tail() {
        let (mut worker, mut input, mut output) = buffers(1, 1, 2);
        let control = sweep().control();
        worker.configure(5, 3, &control);
        worker.send(&[0.25, 0.5, 0., 0., 0.]).unwrap();
        input.capture(&[0_i16], input_at(0));
        output.render(&mut [0_f32; 4], output_at(0));
        input.capture(&[0_i16; 4], input_at(0));

        worker
            .receive(&mut InputBlock::new(&mut [0.; 5], &mut [false]))
            .unwrap();

        control.stop();

        assert!(matches!(worker.drain_output(), Err(Failure::Stopped)));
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
    fn predicted_device_playback_must_fit_even_when_callbacks_keep_up() {
        let (mut worker, mut input, mut output) = buffers(1, 1, 1024);
        // At 48 kHz the device predicts 768 frames of delay before prefill.
        // The callbacks alternate normally, but the tail allows only 416.
        worker.configure(4096, 1440, &sweep().control());
        worker.send(&[0.5; 2656]).unwrap();
        let mut native = [99_f32; 256];

        input.capture(&[0_i16; 256], input_at(8000));
        output.render(&mut native, output_at(8016));
        let result = worker.receive(&mut InputBlock::new(&mut [0.; 256], &mut [false]));

        assert!(matches!(result, Err(Failure::LatePlayback)));
        assert_eq!(native, [0.; 256]);
    }

    #[test]
    fn coverage_rounds_up_only_beyond_timestamp_precision() {
        let (_, _, mut output) = super::buffers(1, 1, 1024, 96_000, false);
        let mut time = output_at(9000);
        // 136 ms is exactly 13,056 frames. A floating-point conversion
        // can add a spurious fraction of a frame before ceiling division.
        time.playback += Duration::from_nanos(136_000_003);

        let exact = output.playback_position(StreamInstant::ZERO, 0, time);
        time.playback += Duration::from_nanos(1);
        let late = output.playback_position(StreamInstant::ZERO, 0, time);

        assert_eq!(exact, 13_056);
        assert_eq!(late, 13_057);
    }

    #[test]
    fn a_sweep_can_exactly_fill_the_recording_at_standard_rates() {
        const PERIOD: usize = 256;
        const PREFILL: usize = 1024;
        const TAIL: usize = PREFILL + 2 * PERIOD;
        const STIMULUS: usize = 64 * PERIOD;
        const TOTAL: usize = STIMULUS + TAIL;
        for rate in [96_000, 44_100, 48_000, 88_200, 192_000] {
            let (mut worker, mut input, mut output) = super::buffers(1, 1, PREFILL, rate, false);
            worker.configure(TOTAL, TAIL, &sweep().control());
            let period_time =
                |i: usize| Duration::from_secs_f64((i * PERIOD) as f64 / f64::from(rate));
            let mut native = [0_f32; PERIOD];
            let mut samples = [0_f32; PERIOD];
            let mut flags = [false];

            // CPAL reports each callback and each one-period delay to the
            // nearest nanosecond. The prefill and both delays fit exactly.
            for i in 0..TOTAL / PERIOD {
                let mut adc = input_at(1000);
                adc.capture += period_time(i);
                adc.callback = adc.capture + period_time(1);
                let mut dac = output_at(9000);
                dac.callback += period_time(i);
                dac.playback = dac.callback + period_time(1);

                let level = if i * PERIOD < STIMULUS { 0.5 } else { 0. };
                worker.send(&[level; PERIOD]).unwrap();
                input.capture(&[0_i16; PERIOD], adc);
                output.render(&mut native, dac);
                if (i + 1) * PERIOD == TOTAL {
                    dac.callback += period_time(1);
                    dac.playback += period_time(1);
                    output.render(&mut [0_f32; PREFILL], dac);
                }
                let result = worker.receive(&mut InputBlock::new(&mut samples, &mut flags));

                assert!(result.is_ok(), "{rate} Hz, callback {i}: {result:?}");
            }
            worker.drain_output().unwrap();
        }
    }

    #[test]
    fn independent_clocks_count_local_delays_and_recheck_later_predictions() {
        // A 1 kHz stream with a six-frame tail can fit two frames of
        // prefill, three of input latency and one queued at the DAC.
        let (mut worker, mut input, mut output) = super::buffers(1, 1, 2, 1000, false);
        worker.configure(10, 6, &sweep().control());
        worker.send(&[0.5; 4]).unwrap();
        let mut adc = input_at(1000);
        adc.callback += Duration::from_millis(3);
        let mut dac = output_at(9000);
        dac.callback -= Duration::from_millis(1);

        input.capture(&[0_i16], adc);
        output.render(&mut [0_f32; 2], dac);
        worker
            .receive(&mut InputBlock::new(&mut [0.], &mut [false]))
            .unwrap();

        let start = worker.status.playback.get().unwrap();
        assert_eq!(start.captured_frames, 1);

        // The second prediction slips by a frame after prefill. There
        // have been no more input callbacks, so the queue still looks safe.
        let mut native = [99_f32; 2];
        output.render(&mut native, output_at(9003));
        let result = worker.send(&[]);

        assert!(matches!(result, Err(Failure::LatePlayback)));
        assert_eq!(native, [0.; 2]);
    }

    #[test]
    fn independent_clocks_keep_a_stronger_bound_from_an_intermediate_callback() {
        // A 1 kHz stream with a two-frame DAC queue. In the fractional
        // case the first projection of 6.6 frames would round to seven,
        // hiding the stronger observation at the second callback.
        for (input_frames, playback_us) in [
            ([2, 3, 1], [2000, 4000, 7000]),
            ([3, 2, 2], [2000, 3600, 6300]),
            ([3, 2, 2], [2000, 3600, 5800]),
        ] {
            let (mut worker, mut input, mut output) = super::buffers(1, 1, 4, 1000, false);
            worker.configure(11, 9, &sweep().control());
            worker.send(&[0.5; 2]).unwrap();
            let prediction = |us| {
                let mut time = output_at(9000);
                time.playback += Duration::from_micros(us);
                time.callback = time.playback - Duration::from_millis(2);
                time
            };
            let mut native = [99_f32; 2];

            input.capture(&[0_i16; 3][..input_frames[0]], input_at(1000));
            output.render(&mut native, prediction(playback_us[0]));
            input.capture(
                &[0_i16; 3][..input_frames[1]],
                input_at(1000 + input_frames[0] as u64),
            );
            output.render(&mut native, prediction(playback_us[1]));
            worker.send(&[]).unwrap();

            // From frame seven, more than two ms leaves too little
            // room for the two stimulus frames before frame 11.
            input.capture(&[0_i16; 3][..input_frames[2]], input_at(1005));
            output.render(&mut native, prediction(playback_us[2]));
            let result = worker.send(&[]);

            assert!(
                matches!(result, Err(Failure::LatePlayback)),
                "{playback_us:?}"
            );
            assert_eq!(native, [0.; 2]);
            assert_eq!(
                worker.status.playback.get().unwrap().timestamp,
                prediction(playback_us[0]).playback
            );
        }
    }

    #[test]
    fn late_playback_cannot_catch_up_by_requesting_one_large_block() {
        let (mut worker, mut input, mut output) = buffers(1, 1, 2);
        worker.configure(6, 3, &sweep().control());
        worker.send(&[0.5, 0.5, 0.5, 0., 0., 0.]).unwrap();
        input.capture(&[0_i16; 5], input_at(0));
        let mut native = [99_f32; 8];

        output.render(&mut native, output_at(0));
        input.capture(&[0_i16], input_at(0));
        let result = worker.receive(&mut InputBlock::new(&mut [0.; 6], &mut [false]));

        assert!(matches!(result, Err(Failure::LatePlayback)));
        assert_eq!(native, [0.; 8]);
    }

    #[test]
    fn input_advancing_during_output_conversion_cannot_lose_the_sweep() {
        let (mut worker, mut input, mut output) = buffers(1, 1, 2);
        worker.configure(5, 3, &sweep().control());
        worker.send(&[0.25, 0.5, 0., 0., 0.]).unwrap();
        input.capture(&[0_i16], input_at(0));
        let mut native = [99_f32; 4];

        // Simulate preemption before this callback can submit any audio.
        output.render_with(&mut native, output_at(0), |value| {
            if value == 0.25 {
                input.capture(&[0_i16; 3], input_at(0));
            }
            value
        });
        input.capture(&[0_i16], input_at(0));
        output.render(&mut [0_f32; 3], output_at(0));
        let result = worker.receive(&mut InputBlock::new(&mut [0.; 5], &mut [false]));

        assert!(matches!(result, Err(Failure::LatePlayback)));
        assert_eq!(native, [0.; 4]);
    }
}
