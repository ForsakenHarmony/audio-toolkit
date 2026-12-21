use super::{MeasurementWorkspace, Measurements};
use audio_toolkit_shell::{
    title_menu::{action, Menus},
    TitleBar, Workspace, WorkspaceHost,
};
use gpui::{Context, Entity, IntoElement};

gpui::actions!(measurement, [ToggleShortcuts]);

impl WorkspaceHost for MeasurementWorkspace {
    fn workspace(&self) -> &Workspace<Measurements> {
        &self.workspace
    }

    fn workspace_mut(&mut self) -> &mut Workspace<Measurements> {
        &mut self.workspace
    }

    fn title(&self) -> &TitleBar {
        &self.title
    }

    fn title_mut(&mut self) -> &mut TitleBar {
        &mut self.title
    }

    fn settings_menu(&self, menus: &Entity<Menus>, _: &Context<Self>) -> impl IntoElement {
        let label = if self.show_shortcuts {
            "Hide status bar shortcuts"
        } else {
            "Show status bar shortcuts"
        };
        action(menus, label, ToggleShortcuts)
    }
}
