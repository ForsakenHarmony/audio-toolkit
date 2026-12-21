use super::{MeasurementWorkspace, View};
use audio_toolkit_shell::{
    title_menu::{action, device_command, divider, Menus},
    TitleBar, Workspace, WorkspaceHost,
};
use gpui::{div, prelude::*, Context, Entity, SharedString};

gpui::actions!(measurement, [ToggleShortcuts]);

impl WorkspaceHost for MeasurementWorkspace {
    fn workspace(&self) -> &Workspace<View> {
        &self.workspace
    }

    fn workspace_mut(&mut self) -> &mut Workspace<View> {
        &mut self.workspace
    }

    fn title(&self) -> &TitleBar {
        &self.title
    }

    fn title_mut(&mut self) -> &mut TitleBar {
        &mut self.title
    }

    fn device_label(&self) -> Option<SharedString> {
        Some(self.device_summary())
    }

    fn device_menu_opened(&mut self, cx: &mut Context<Self>) {
        self.ensure_discovered(cx);
    }

    fn device_menu(&self, window: &gpui::Window, cx: &Context<Self>) -> impl IntoElement {
        self.audio_setup(window, cx)
    }

    fn settings_menu(&self, menus: &Entity<Menus>, _: &Context<Self>) -> impl IntoElement {
        let label = if self.show_shortcuts {
            "Hide status bar shortcuts"
        } else {
            "Show status bar shortcuts"
        };
        let shortcuts = action(menus, label, ToggleShortcuts);
        div()
            .flex()
            .flex_col()
            .child(shortcuts)
            .child(divider())
            .child(device_command(menus))
    }
}
