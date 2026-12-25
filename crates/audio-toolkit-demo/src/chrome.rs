mod footer;
mod menus;

pub(crate) use audio_toolkit_shell::{keycap, TitleBar};
#[cfg(all(test, debug_assertions))]
pub(crate) use audio_toolkit_shell::{ResetLayout, Undo};
pub(crate) use footer::footer;

pub(crate) const CAPTURE_LIVE: &str = "Capture live";

gpui::actions!(
    chrome,
    [
        CaptureLive,
        TogglePause,
        SoloSelected,
        ShowAll,
        LiveOnly,
        ReturnToLatest,
        ToggleMaximize
    ]
);

#[cfg(all(test, debug_assertions))]
mod tests;

use crate::{workspace::Workspace, AudioToolkitApp};
use audio_toolkit_shell::{title_menu::Menus, WorkspaceHost};
use gpui::{Context, Div, Entity};

impl WorkspaceHost for AudioToolkitApp {
    fn workspace(&self) -> &Workspace {
        &self.workspace
    }
    fn workspace_mut(&mut self) -> &mut Workspace {
        &mut self.workspace
    }
    fn title(&self) -> &TitleBar {
        &self.title
    }
    fn title_mut(&mut self) -> &mut TitleBar {
        &mut self.title
    }

    fn clear_tile_interactions(&mut self) {
        AudioToolkitApp::clear_tile_interactions(self);
    }

    fn device_label(&self) -> Option<gpui::SharedString> {
        Some("Scarlett 4i4 · 48 kHz".into())
    }

    fn project_commands(&self, list: Div, menus: &Entity<Menus>, _cx: &gpui::App) -> Div {
        menus::project_commands(list, menus)
    }

    fn plot_settings(&self, form: &audio_toolkit_ui::Form, cx: &Context<Self>) -> Option<Div> {
        Some(menus::plots(form, &self.comparison, cx))
    }

    fn audio_setup(
        &self,
        form: &audio_toolkit_ui::Form,
        _: &Context<Self>,
    ) -> audio_toolkit_shell::title_menu::AudioSetup {
        menus::device(form)
    }
}
