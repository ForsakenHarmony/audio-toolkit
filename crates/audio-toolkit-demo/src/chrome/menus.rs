use audio_toolkit_theme::THEME;
use gpui::{div, prelude::*, rgb, App, Entity, Global, IntoElement};

use super::{LiveOnly, ShowAll, SoloSelected};
use crate::{comparison::Comparison, AudioToolkitApp};
use audio_toolkit_shell::title_menu::{action, command, divider, entry, Menu, Menus};

#[derive(Default)]
struct HideShortcuts(bool);
impl Global for HideShortcuts {}

pub(super) fn show_hints(cx: &App) -> bool {
    !cx.try_global::<HideShortcuts>().is_some_and(|s| s.0)
}

pub(super) fn project_commands(list: gpui::Div, menus: &Entity<Menus>) -> gpui::Div {
    let disabled = |label| entry(label).opacity(THEME.opacity.disabled_menu);
    list.child(
        action(menus, super::CAPTURE_LIVE, super::CaptureLive)
            .justify_between()
            .child(super::keycap("C")),
    )
    .child(disabled("Export selected trace…"))
    .child(divider())
    .child(action(menus, "Solo selected trace", SoloSelected))
    .child(action(menus, "Show all traces", ShowAll))
    .child(action(menus, "Show live only", LiveOnly))
    .child(action(menus, "Return to latest", super::ReturnToLatest))
    .child(action(
        menus,
        "Maximize / restore pane",
        super::ToggleMaximize,
    ))
}

pub(super) fn settings(
    menus: &Entity<Menus>,
    data: &Comparison,
    cx: &gpui::Context<AudioToolkitApp>,
) -> impl IntoElement {
    let toggle = |label: &'static str, enabled: bool, change: fn(&mut Comparison)| {
        let owner = cx.weak_entity();
        command(label, move |_, cx| {
            let _ = owner.update(cx, |this, cx| this.edit(cx, change));
        })
        .justify_between()
        .child(
            div()
                .text_color(rgb(THEME.colors.muted))
                .child(if enabled { "On" } else { "Off" }),
        )
    };
    let menus = menus.clone();
    let hints = show_hints(cx);
    div()
        .flex()
        .flex_col()
        .child(entry("Display").font_weight(THEME.font.bold))
        .child(toggle(
            "Minor frequency lines",
            data.display.minor_grid,
            |c| c.display.minor_grid = !c.display.minor_grid,
        ))
        .child(toggle(
            "Coherence overlay",
            data.display.coherence_overlay,
            |c| c.display.coherence_overlay = !c.display.coherence_overlay,
        ))
        .child(
            command("Status bar shortcuts", move |_, cx| {
                cx.default_global::<HideShortcuts>().0 = hints;
                cx.refresh_windows();
            })
            .justify_between()
            .child(div().text_color(rgb(THEME.colors.muted)).child(if hints {
                "On"
            } else {
                "Off"
            })),
        )
        .child(divider())
        .child(command("Audio device…", move |window, cx| {
            Menus::set(&menus, Some(Menu::Device), window, cx);
        }))
}

pub(super) fn device() -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .child(entry("Scarlett 4i4").font_weight(THEME.font.bold))
        .children(
            [
                ("Project rate", "48 kHz"),
                ("Device rate", "48 kHz"),
                ("Buffer", "128 samples"),
                ("Round trip", "7.4 ms"),
                ("Dropouts", "0 in 60 s"),
            ]
            .map(|(name, value)| {
                entry(name)
                    .justify_between()
                    .text_color(rgb(THEME.colors.muted))
                    .child(div().text_color(rgb(THEME.colors.text)).child(value))
            }),
        )
        .child(divider())
        .child(entry("Simulated audio").text_color(rgb(THEME.colors.muted)))
}
