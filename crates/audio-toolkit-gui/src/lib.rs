//! Measurement starts with an empty, unsaved project and fake audio.
mod capture;
mod measurement;

use gpui::{App, AppContext, Entity, Render, Window};
use measurement::MeasurementWorkspace;

/// Build the same empty workspace in a headless window for visual checks.
pub fn measurement_workspace(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
    cx.new(|cx| MeasurementWorkspace::new(window, cx))
}

pub fn open_main_window(cx: &mut App) {
    audio_toolkit_shell::open_main_window(
        cx,
        audio_toolkit_shell::workspace_menus(),
        MeasurementWorkspace::new,
    );
}
