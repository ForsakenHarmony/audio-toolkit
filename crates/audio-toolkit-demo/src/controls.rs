//! Simulated controls for the comparison workspace. No device or playback is opened.
mod delay;
mod drag;
mod dropdown;
mod live;
mod meter;
#[cfg(all(test, debug_assertions))]
mod tests;
mod transfer;
mod transport;

use audio_toolkit_ui::{button, leader, row, Form};
use gpui::{px, Window};

pub(crate) use delay::DelayEdit;
pub(crate) use drag::Drag;
pub(crate) use transport::Transport;

fn form(window: &Window) -> Form {
    Form::new(window.viewport_size().height <= px(crate::metrics::COMPACT_HEIGHT))
}
