//! Headless duplex sweep capture and offline analysis.
//!
//! Run a [`SweepCapture`] with a [`DuplexBackend`]. The resulting [`SweepRecording`]
//! keeps the selected inputs and the exact [`SweepPlayback`]. [`SweepAnalysis`]
//! selects the response input each time it runs.

mod analysis;
mod backend;
mod capture;
mod control;
pub mod devices;
mod fake;
mod input;
mod input_block;
mod recording;
mod sweep;
mod transfer;

pub use analysis::{AnalysisError, ChannelRole, ImpulsePoint, Measurement, SweepAnalysis};
pub use backend::*;
pub use capture::{CaptureError, SweepCapture, SweepCaptureSettings};
pub use control::{CaptureControl, CaptureProgress, InputLevel, Progress};
pub use fake::{FakeBackend, FakeConnection, FakeError, FakeStream};
pub use input_block::{InputBlock, InputSample};
pub use recording::*;
pub use sweep::{SignalGenerator, Sweep, SweepError, SweepGenerator, SweepSettings};
pub use transfer::{TransferEstimate, TransferPoint};
