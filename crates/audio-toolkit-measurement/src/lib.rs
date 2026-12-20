//! Headless single-path sweep capture and analysis.

mod sweep;
pub use sweep::{Sweep, SweepError, SweepSettings};

mod capture;
mod fake;
pub use capture::*;
pub use fake::FakeTransport;

mod analysis;
pub use analysis::{AnalysisError, ImpulsePoint, MagnitudePoint, Measurement};
