use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    Ready,
    Preparing,
    /// Frames accepted before the current block. Finishing means all frames are in.
    Recording {
        frames: usize,
        total: usize,
    },
    /// Every frame has been accepted. Closing the stream cannot cancel the recording.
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

/// Per-run control for any caller. Reading the latest value never consumes
/// it. Neither a slow observer nor a dropped controller queues work.
#[derive(Clone, Debug)]
pub struct CaptureControl(Arc<Mutex<Progress>>);

impl CaptureControl {
    pub(crate) fn new() -> Self {
        Self(Arc::new(Mutex::new(Progress::Ready)))
    }

    pub fn progress(&self) -> Progress {
        *self.0.lock().unwrap()
    }

    /// Request cancellation at the next block boundary. Safe to repeat.
    pub fn stop(&self) {
        let mut state = self.0.lock().unwrap();

        if state.can_stop() {
            *state = Progress::Stopping;
        }
    }

    // Only the coordinator writes progress. Never hold the lock during I/O.
    pub(crate) fn advance(&self, next: Progress) -> bool {
        let mut state = self.0.lock().unwrap();

        if *state == Progress::Stopping {
            return false;
        }

        *state = next;
        true
    }

    // Publish a terminal state only after the backend stream has dropped.
    pub(crate) fn finish(&self, next: Progress) -> bool {
        let mut state = self.0.lock().unwrap();

        if *state == Progress::Stopping {
            *state = Progress::Cancelled;
            return false;
        }

        *state = next;
        true
    }
}
