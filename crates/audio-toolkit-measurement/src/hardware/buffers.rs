use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, OnceLock,
    },
    time::{Duration, Instant},
};

use rtrb::{Consumer, Producer, RingBuffer};

use super::Failure;
use crate::{InputBlock, InputSample};

pub(super) struct Status {
    pub capture: OnceLock<Duration>,
    pub playback: OnceLock<Duration>,
    failed: AtomicBool,
    error: OnceLock<Failure>,
    finishing: AtomicBool,
}

impl Status {
    pub fn fail(&self, error: Failure) {
        // Only one callback may initialize the cause. The other callbacks
        // must never wait for it, even on simultaneous driver errors.
        if !self.failed.swap(true, Ordering::AcqRel) {
            let _ = self.error.set(error);
        }
    }

    pub fn draining(&self) -> bool {
        self.finishing.load(Ordering::Acquire)
    }

    fn check(&self) -> Result<(), Failure> {
        self.error.get().cloned().map_or(Ok(()), Err)
    }
}

pub(super) struct Worker {
    pub status: Arc<Status>,
    input: Consumer<(f32, bool)>,
    output: Producer<f32>,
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
        failed: AtomicBool::new(false),
        error: OnceLock::new(),
        finishing: AtomicBool::new(false),
    });
    let (send, input) = RingBuffer::new(4 * prefill * inputs);
    let (mut output, receive) = RingBuffer::new(4 * prefill * outputs);
    output.write_chunk(prefill * outputs).unwrap().commit_all();

    (
        Worker {
            status: status.clone(),
            input,
            output,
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
        if self.status.draining() {
            return;
        }
        if data.is_empty() || !data.len().is_multiple_of(self.channels) {
            self.status.fail(Failure::ShortTransfer("input"));
            return;
        }
        let Ok(chunk) = self.samples.write_chunk_uninit(data.len()) else {
            self.status.fail(Failure::Overrun);
            return;
        };
        self.status.capture.get_or_init(|| timestamp);
        chunk.fill_from_iter(data.iter().map(|sample| sample.convert()));
    }
}

impl Output {
    pub fn render<T: cpal::Sample + cpal::FromSample<f32>>(
        &mut self,
        data: &mut [T],
        timestamp: Duration,
    ) {
        data.fill(T::EQUILIBRIUM);
        if data.is_empty() || !data.len().is_multiple_of(self.channels) {
            self.status.fail(Failure::ShortTransfer("output"));
            return;
        }
        // Never start the reference timeline before the ADC has supplied audio.
        if self.status.capture.get().is_none() || self.status.failed.load(Ordering::Acquire) {
            return;
        }
        self.status.playback.get_or_init(|| timestamp);
        let finishing = self.status.draining();
        let count = data.len().min(self.samples.slots());
        if count < data.len() && !finishing {
            self.status.fail(Failure::Underrun);
            return;
        }
        // The worker is the only producer, so available samples cannot disappear.
        let chunk = self.samples.read_chunk(count).unwrap();
        for (native, value) in data.iter_mut().zip(chunk) {
            *native = T::from_sample(value);
        }
    }
}

impl Worker {
    pub fn send(&mut self, data: &[f32]) -> Result<(), Failure> {
        self.status.check()?;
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

    pub fn drain(&self) -> Result<(), Failure> {
        self.status.finishing.store(true, Ordering::Release);
        self.wait("output", |worker| {
            worker.output.slots() == worker.output.buffer().capacity()
        })
    }

    fn wait(&self, direction: &'static str, ready: impl Fn(&Self) -> bool) -> Result<(), Failure> {
        let deadline = Instant::now() + Duration::from_secs(1);
        loop {
            self.status.check()?;
            if ready(self) {
                return self.status.check();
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

            worker.status.check().unwrap();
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
        assert!(matches!(
            worker.send(&[0.]),
            Err(Failure::ShortTransfer("input"))
        ));

        let (mut worker, mut input, _) = buffers(2, 1, 2);
        input.capture(&[0.; 18], Duration::ZERO);
        assert!(matches!(worker.send(&[0.]), Err(Failure::Overrun)));

        let (mut worker, mut input, mut output) = buffers(2, 1, 2);
        input.capture(&[0.; 2], Duration::ZERO);
        output.render(&mut [0.; 3], Duration::ZERO);
        assert!(matches!(worker.send(&[0.]), Err(Failure::Underrun)));

        let (mut worker, _, _) = buffers(2, 1, 2);
        assert!(matches!(worker.send(&[0.; 7]), Err(Failure::OutputFull)));
    }

    #[test]
    fn missing_input_cannot_stall_the_worker_forever() {
        let (mut worker, _input, _output) = buffers(1, 1, 2);

        let result = worker.receive(&mut InputBlock::new(&mut [0.], &mut [false]));

        assert!(matches!(result, Err(Failure::Timeout("input"))));
    }
}
