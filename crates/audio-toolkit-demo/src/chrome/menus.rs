use audio_toolkit_theme::{ui, THEME};
use gpui::{div, prelude::*, rgb, Div, Entity};

use super::{LiveOnly, ShowAll, SoloSelected};
use crate::{comparison::Comparison, AudioToolkitApp};
use audio_toolkit_shell::title_menu::{action, disabled_command, divider, AudioSetup, Menus};
use audio_toolkit_ui::{field, switch, Form};

pub(super) fn project_commands(list: gpui::Div, menus: &Entity<Menus>) -> gpui::Div {
    list.child(
        action(menus, super::CAPTURE_LIVE, super::CaptureLive)
            .justify_between()
            .child(super::keycap("C")),
    )
    .child(disabled_command("Export selected trace…"))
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

pub(super) fn plots(form: &Form, data: &Comparison, cx: &gpui::Context<AudioToolkitApp>) -> Div {
    let toggle = |label: &'static str, enabled: bool, change: fn(&mut Comparison)| {
        let owner = cx.weak_entity();
        field(
            label,
            switch(label, label, enabled).on_change(move |_, _, _, cx| {
                let _ = owner.update(cx, |this, cx| this.edit(cx, change));
            }),
        )
    };
    form.group()
        .gap(ui(form.gap))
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
}

pub(super) fn device(form: &Form) -> AudioSetup {
    let fields = form.group().gap(ui(form.gap)).children(
        [
            ("Audio device", "Scarlett 4i4"),
            ("Project rate", "48 kHz"),
            ("Device rate", "48 kHz"),
            ("Buffer", "128 samples"),
            ("Round trip", "7.4 ms"),
            ("Dropouts", "0 in 60 s"),
        ]
        .map(|(name, value)| field(name, div().text_color(rgb(THEME.colors.value)).child(value))),
    );
    AudioSetup {
        fields,
        action: div()
            .debug_selector(|| "simulated-audio".into())
            .text_color(rgb(THEME.colors.muted))
            .child("Simulated audio")
            .into_any_element(),
    }
}
