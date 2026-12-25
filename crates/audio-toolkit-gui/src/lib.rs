//! Measurement starts with an empty, unsaved project and fake audio.
mod capture;
mod measurement;

use audio_toolkit_shell as shell;
use gpui::{App, AppContext, Entity, KeyBinding, MenuItem, Render, Window};
use measurement::MeasurementWorkspace;

/// Build the same empty workspace in a headless window for visual checks.
pub fn measurement_workspace(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
    cx.new(|cx| MeasurementWorkspace::new(window, cx))
}

gpui::actions!(measurement, [NewWindow]);

struct ProjectWindows {
    count: usize,
}

impl gpui::Global for ProjectWindows {}

fn init(cx: &mut App) {
    if cx.has_global::<ProjectWindows>() {
        return;
    }
    cx.set_global(ProjectWindows { count: 0 });
    audio_toolkit_theme::load_fonts(cx);
    audio_toolkit_ui::init(cx);
    let key = if cfg!(target_os = "macos") {
        "cmd-n"
    } else {
        "ctrl-n"
    };
    cx.bind_keys([KeyBinding::new(key, NewWindow, None)]);
    cx.on_action(|_: &NewWindow, cx| shell::open_window(cx, MeasurementWorkspace::new));
}

pub fn open_main_window(cx: &mut App) {
    init(cx);
    shell::init_workspace(cx, vec![MenuItem::action("New Window", NewWindow)]);
    shell::open_window(cx, MeasurementWorkspace::new);
}
