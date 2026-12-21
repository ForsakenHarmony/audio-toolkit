use super::MeasurementWorkspace;
use audio_toolkit_shell as shell;
use audio_toolkit_tiling::Pane;
use gpui::{div, prelude::*, Div};

impl MeasurementWorkspace {
    pub(super) fn footer(&self) -> Div {
        let layout = self.workspace.layout();
        let active = layout.active().map_or("No tiles", |tile| tile.pane.name());
        shell::footer(active)
            .when(self.show_shortcuts && layout.active().is_some(), |row| {
                if layout.maximized().is_some() {
                    row.child(shell::shortcut("Esc", "Restore tile"))
                } else {
                    row.when(layout.has_multiple_tiles(), |row| {
                        row.child(shell::shortcut("Drag", "Dock tile"))
                    })
                    .child(shell::shortcut("Alt-drag", "Copy tile"))
                }
            })
            .child(div().flex_1())
            .children(shell::layout_buttons(self.workspace.tiling().can_undo()))
            .child(shell::status("Idle"))
    }
}
