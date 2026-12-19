//! The desktop workspace, simulated traces, and native window setup.
mod app;
mod chrome;
mod comparison;
mod controls;
mod demo;
mod header;
mod history;
mod inspector;
mod layout;
mod menu;
mod metrics;
mod pane;
mod plots;
mod project;
mod shortcuts;
mod workspace;

pub use app::AudioToolkitApp;
pub fn open_main_window(cx: &mut gpui::App) {
    audio_toolkit_shell::open_main_window(cx, AudioToolkitApp::new);
}

#[cfg(all(test, debug_assertions))]
mod test_support;
