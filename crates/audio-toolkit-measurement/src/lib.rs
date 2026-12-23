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
mod hardware;
mod input;
mod input_block;
mod recording;
mod sweep;
mod transfer;

pub use analysis::{AnalysisError, ChannelRole, ImpulsePoint, Measurement, SweepAnalysis};
pub use backend::*;
pub use capture::{CaptureError, SweepCapture, SweepCaptureSettings};
pub use control::{CaptureControl, Progress};
pub use fake::{FakeBackend, FakeConnection, FakeError, FakeStream};
pub use hardware::{CpalBackend, CpalError, CpalStream, Failure as CpalFailure};
pub use input_block::{InputBlock, InputSample};
pub use recording::*;
pub use sweep::{SignalGenerator, Sweep, SweepError, SweepGenerator, SweepSettings};
pub use transfer::{TransferEstimate, TransferPoint};
