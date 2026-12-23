use audio_toolkit_units::SamplePeak;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    Ready,
    Preparing,
    /// Complete input frames accepted. At `total`, queued playback may still be draining.
    Recording {
        frames: usize,
        total: usize,
    },
    /// Input and playback are complete. Closing the stream cannot cancel the recording.
    Finishing,
    Stopping,
    Cancelled,
    Failed,
    Recorded,
}

impl Progress {
    /// Stop is accepted up to the transition into Finishing.
    pub fn can_stop(self) -> bool {
        matches!(self, Self::Ready | Self::Preparing | Self::Recording { .. })
    }
}

/// Latest complete block for one selected input.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InputLevel {
    pub peak: SamplePeak,
    /// Number of blocks containing a native full-scale sample this sweep.
    /// Compare with the last acknowledged count, even if polling skipped blocks.
    pub full_scale_blocks: usize,
}

/// Progress and levels from the same block boundary. Levels start silent
/// and remain readable after stream teardown.
#[derive(Clone, Debug)]
pub struct CaptureProgress {
    pub progress: Progress,
    pub playback: SamplePeak,
    /// In the order requested by the caller.
    pub inputs: Vec<InputLevel>,
}

impl CaptureProgress {
    fn advance(&mut self, next: Progress) -> bool {
        if self.progress == Progress::Stopping {
            return false;
        }
        self.progress = next;
        true
    }
}

/// Per-run control for any caller. Reading the latest value never consumes
/// it. Neither a slow observer nor a dropped controller queues work.
#[derive(Clone, Debug)]
pub struct CaptureControl(Arc<Mutex<CaptureProgress>>);

impl CaptureControl {
    pub(crate) fn new(input_count: usize) -> Self {
        Self(Arc::new(Mutex::new(CaptureProgress {
            progress: Progress::Ready,
            playback: SamplePeak::default(),
            inputs: vec![InputLevel::default(); input_count],
        })))
    }

    pub fn progress(&self) -> Progress {
        self.0.lock().unwrap().progress
    }

    pub fn snapshot(&self) -> CaptureProgress {
        self.0.lock().unwrap().clone()
    }

    /// Request cancellation at the next block boundary. Safe to repeat.
    pub fn stop(&self) {
        let mut state = self.0.lock().unwrap();

        if state.progress.can_stop() {
            state.progress = Progress::Stopping;
        }
    }

    // Only the coordinator writes progress. Never hold the lock during I/O.
    pub(crate) fn advance(&self, next: Progress) -> bool {
        self.0.lock().unwrap().advance(next)
    }

    pub(crate) fn publish_block(
        &self,
        next: Progress,
        playback: SamplePeak,
        inputs: &[InputLevel],
    ) -> bool {
        let mut state = self.0.lock().unwrap();
        // Stop discards the recording, but the device already delivered this block.
        state.playback = playback;
        state.inputs.copy_from_slice(inputs);
        state.advance(next)
    }

    // Publish a terminal state only after the backend stream has dropped.
    pub(crate) fn finish(&self, next: Progress) -> bool {
        let mut state = self.0.lock().unwrap();

        if state.progress == Progress::Stopping {
            state.progress = Progress::Cancelled;
            return false;
        }

        state.progress = next;
        true
    }
}
