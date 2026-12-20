//! Headless audio I/O, single-sweep capture and offline analysis.

mod analysis;
mod backend;
mod capture;
mod control;
mod fake;
mod recording;
mod sweep;

pub use analysis::{AnalysisError, ImpulsePoint, MagnitudePoint, Measurement, SweepAnalysis};
pub use backend::*;
pub use capture::{Capture, CaptureError, CaptureSettings};
pub use control::{CaptureControl, Progress};
pub use fake::{FakeBackend, FakeConnection, FakeError, FakeStream};
pub use recording::*;
pub use sweep::{SignalGenerator, Sweep, SweepError, SweepGenerator, SweepSettings};
