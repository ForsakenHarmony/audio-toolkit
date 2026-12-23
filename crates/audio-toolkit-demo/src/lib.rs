//! The simulated comparison workspace and visual reference.
mod app;
mod chrome;
mod comparison;
mod controls;
mod demo;
mod header;
mod history;
mod inspector;
mod layout;
mod metrics;
mod pane;
mod plots;
mod project;
mod shortcuts;
mod workspace;

pub use app::AudioToolkitApp;
pub fn open_main_window(cx: &mut gpui::App) {
    audio_toolkit_shell::open_main_window(
        cx,
        audio_toolkit_shell::workspace_menus(),
        AudioToolkitApp::new,
    );
}

#[cfg(all(test, debug_assertions))]
mod test_support;
