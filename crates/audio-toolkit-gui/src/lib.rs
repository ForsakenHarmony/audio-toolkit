//! The desktop workspace, simulated traces, and native window setup.
mod app;
mod chrome;
mod comparison;
mod controls;
mod demo;
mod divider;
mod dock_overlay;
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
mod tile_menu;
mod window;
mod workspace;

pub use app::AudioToolkitApp;
pub use window::open_main_window;

gpui::actions!(audio_toolkit, [CloseWindow]);

#[cfg(all(test, debug_assertions))]
mod test_support;
