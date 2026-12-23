//! Shared audio controls for the desktop workspaces.
mod bar;
mod clip;
mod meters;
mod scale;

pub use bar::level_bar;
pub use clip::{clip_light, CLIPPING_TOOLTIP};
pub use meters::LevelMeters;
pub use scale::meter_scale;
