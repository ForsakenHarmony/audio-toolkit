//! Measurement starts with an empty, unsaved project and the last valid audio setup.
mod audio_defaults;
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

#[derive(Default)]
struct ProjectWindows {
    count: usize,
    exporting_frd: bool,
    labels: std::collections::HashMap<gpui::EntityId, String>,
}

impl gpui::Global for ProjectWindows {}

impl ProjectWindows {
    fn label(&mut self, id: gpui::EntityId, name: &str) -> String {
        self.labels.remove(&id);
        let mut label = name.to_owned();
        let mut suffix = 2;
        while self.labels.values().any(|other| other == &label) {
            label = format!("{name} ({suffix})");
            suffix += 1;
        }
        self.labels.insert(id, label.clone());
        label
    }
}

fn init(cx: &mut App) {
    if cx.has_global::<ProjectWindows>() {
        return;
    }
    cx.set_global(ProjectWindows::default());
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
    #[cfg(target_os = "linux")]
    audio_toolkit_ui::install_alerts(cx);
    init(cx);
    audio_defaults::load(cx);
    shell::init_workspace(cx, vec![MenuItem::action("New Window", NewWindow)]);
    shell::open_window(cx, MeasurementWorkspace::new);
}
