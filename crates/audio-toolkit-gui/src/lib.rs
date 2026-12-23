//! Measurement starts with an empty, unsaved project and fake audio.
mod capture;
mod measurement;

pub fn open_main_window(cx: &mut gpui::App) {
    audio_toolkit_shell::open_main_window(
        cx,
        audio_toolkit_shell::workspace_menus(),
        measurement::MeasurementWorkspace::new,
    );
}
