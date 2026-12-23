//! Headless duplex sweep capture and deterministic fake audio.
//!
//! Run a [`SweepCapture`] with a [`DuplexBackend`]. The resulting [`SweepRecording`]
//! keeps the selected inputs and the exact [`SweepPlayback`].

mod backend;
mod capture;
mod control;
mod fake;
mod input;
mod input_block;
mod recording;
mod sweep;

pub use backend::*;
pub use capture::{CaptureError, SweepCapture, SweepCaptureSettings};
pub use control::{CaptureControl, CaptureProgress, InputLevel, Progress};
pub use fake::{FakeBackend, FakeConnection, FakeError, FakeStream};
pub use input_block::{float_reaches_full_scale, InputBlock};
pub use recording::*;
pub use sweep::{SignalGenerator, Sweep, SweepError, SweepGenerator, SweepSettings};
