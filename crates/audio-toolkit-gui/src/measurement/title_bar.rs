use super::{project::ExportFrd, MeasurementWorkspace, View};
use audio_toolkit_shell::{
    title_menu::{action, disabled_command, AudioSetup, Menus},
    TitleBar, Workspace, WorkspaceHost,
};
use gpui::{Context, Div, Entity, ParentElement, SharedString, Styled};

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

    fn project_renamed(&mut self, cx: &mut Context<Self>) {
        if let Some(name) = self.workspace.project() {
            let id = cx.entity_id();
            let label = cx.global_mut::<crate::ProjectWindows>().label(id, name);
            self.workspace.set_project_label(label);
        }
    }

    fn project_commands(&self, list: Div, menus: &Entity<Menus>, cx: &gpui::App) -> Div {
        let shortcut = if cfg!(target_os = "macos") {
            "⌘N"
        } else {
            "Ctrl+N"
        };
        let label = "Export selected FRD…";
        list.child(
            action(menus, "New window", crate::NewWindow)
                .justify_between()
                .child(audio_toolkit_shell::keycap(shortcut)),
        )
        .child(if self.export_selection(cx).is_some() {
            action(menus, label, ExportFrd)
        } else {
            disabled_command(label)
        })
    }

    fn project_history(&self) -> audio_toolkit_tiling::HistoryState {
        self.project.history()
    }

    fn project_editable(&self) -> bool {
        !self.project.busy()
    }

    fn undo_project(&mut self) {
        self.project.undo();
        self.reveal_selection();
    }

    fn redo_project(&mut self) {
        self.project.redo();
        self.reveal_selection();
    }

    fn device_label(&self) -> Option<SharedString> {
        Some(self.device_summary())
    }

    fn device_menu_opened(&mut self, cx: &mut Context<Self>) {
        self.ensure_discovered(cx);
    }

    fn audio_setup(&self, form: &audio_toolkit_ui::Form, cx: &Context<Self>) -> AudioSetup {
        self.audio_fields(form, cx)
    }
}
