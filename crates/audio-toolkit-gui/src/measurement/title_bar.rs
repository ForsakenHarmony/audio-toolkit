use super::{MeasurementWorkspace, View};
use crate::capture::Setup;
use audio_toolkit_shell::{
    title_menu::{action, Menus},
    TitleBar, Workspace, WorkspaceHost,
};
use audio_toolkit_theme::THEME;
use gpui::{div, prelude::*, rgb, Context, Entity, IntoElement};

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

    fn device_label(&self) -> Option<&'static str> {
        Some(match self.project.setup.rate_hz() {
            44100 => "Fake audio · 44.1 kHz ▾",
            _ => "Fake audio · 48 kHz ▾",
        })
    }

    fn device_menu(&self) -> impl IntoElement {
        use audio_toolkit_shell::title_menu::{divider, entry};
        let setup = self.project.setup;
        div()
            .flex()
            .flex_col()
            .child(entry(Setup::DEVICES[setup.device].0).font_weight(THEME.font.bold))
            .children(
                [
                    ("Input", Setup::INPUTS[setup.input]),
                    ("Output", Setup::OUTPUTS[setup.output]),
                    ("Project rate", Setup::RATES[setup.rate].0),
                    ("Delay", "10 ms"),
                ]
                .map(|(name, value)| {
                    entry(name)
                        .justify_between()
                        .text_color(rgb(THEME.colors.muted))
                        .child(div().text_color(rgb(THEME.colors.text)).child(value))
                }),
            )
            .child(divider())
            .child(entry("Fake audio · No hardware").text_color(rgb(THEME.colors.muted)))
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
