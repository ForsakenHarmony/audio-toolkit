use super::{MeasurementWorkspace, View};
use audio_toolkit_shell::{title_menu::AudioSetup, TitleBar, Workspace, WorkspaceHost};
use gpui::{Context, SharedString};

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

    fn audio_setup(&self, form: &audio_toolkit_ui::Form, cx: &Context<Self>) -> AudioSetup {
        self.audio_fields(form, cx)
    }
}
