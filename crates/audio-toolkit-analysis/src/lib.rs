//! Offline analysis of immutable sweep recordings.
//!
//! [`SweepAnalysis`] selects the recorded response input each time it runs.
//! The exact playback samples supply the reference.

mod analysis;
mod frd;
mod transfer;

pub use analysis::{AnalysisError, ChannelRole, ImpulsePoint, Measurement, SweepAnalysis};
pub use frd::write_frd;
pub use transfer::{TransferEstimate, TransferPoint};
