//! Shared audio controls for the desktop workspaces.
mod bar;
mod clip;
mod legend;
mod meters;
mod scale;

pub use bar::level_bar;
pub use clip::{clip_light, CLIPPING_TOOLTIP};
pub use legend::{impulse_peak_readout, magnitude_readout, trace_key};
pub use meters::LevelMeters;
pub use scale::meter_scale;
