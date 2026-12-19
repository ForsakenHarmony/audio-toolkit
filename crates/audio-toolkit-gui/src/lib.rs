//! The Measurement workspace starts without a project, device or simulation.
mod measurement;

pub fn open_main_window(cx: &mut gpui::App) {
    audio_toolkit_shell::open_main_window(cx, measurement::MeasurementWorkspace::new);
}
