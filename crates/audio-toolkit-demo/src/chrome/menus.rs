use audio_toolkit_theme::THEME;
use gpui::{
    deferred, div, prelude::*, px, rgb, Action, App, Div, Entity, FocusHandle, Global, IntoElement,
    Stateful, Window,
};

use super::{LiveOnly, ShowAll, SoloSelected};
use crate::{comparison::Comparison, AudioToolkitApp};
use audio_toolkit_shell::TITLE_BAR_HEIGHT;

#[derive(Default)]
struct HideShortcuts(bool);
impl Global for HideShortcuts {}

pub(super) fn show_hints(cx: &App) -> bool {
    !cx.try_global::<HideShortcuts>().is_some_and(|s| s.0)
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Menu {
    Project,
    Settings,
    Device,
}

pub(super) struct Menus {
    open: Option<Menu>,
    focus: FocusHandle,
    previous: Option<FocusHandle>,
}

impl Menu {
    pub(super) fn trigger(self, menus: &Entity<Menus>, cx: &App) -> Stateful<Div> {
        let open = menus.read(cx).open == Some(self);
        let menus = menus.clone();
        let (name, label) = match self {
            Self::Project => ("project-menu", "Project menu"),
            Self::Settings => ("settings", "Settings"),
            Self::Device => ("audio-device", "Audio device"),
        };
        div()
            .debug_selector(|| name.to_owned())
            .id(name)
            .role(gpui::Role::Button)
            .aria_label(label)
            .aria_expanded(open)
            .focusable()
            .tab_stop(true)
            .focus_visible(|style| style.bg(rgb(THEME.colors.hover)))
            .flex()
            .items_center()
            .justify_center()
            .h(px(21.))
            .rounded(px(THEME.radius.control))
            .cursor_pointer()
            .hover(|style| {
                style
                    .bg(rgb(THEME.colors.hover))
                    .text_color(rgb(THEME.colors.emphasis))
            })
            .when(open, |button| {
                button
                    .bg(rgb(THEME.colors.border))
                    .text_color(rgb(THEME.colors.emphasis))
            })
            .on_click(move |event, window, cx| {
                if self == Self::Project && event.click_count() == 2 {
                    Menus::set(&menus, None, window, cx);
                    window.dispatch_action(Box::new(super::RenameProject), cx);
                } else {
                    Menus::set(&menus, (!open).then_some(self), window, cx);
                }
            })
    }
}

impl Menus {
    pub(super) fn open(&self) -> bool {
        self.open.is_some()
    }

    pub(super) fn new(cx: &App) -> Self {
        Self {
            open: None,
            focus: cx.focus_handle(),
            previous: None,
        }
    }

    pub(super) fn set(menus: &Entity<Self>, menu: Option<Menu>, window: &mut Window, cx: &mut App) {
        menus.update(cx, |state, cx| {
            if state.open.is_none() && menu.is_some() {
                state.previous = window.focused(cx);
                window.focus(&state.focus, cx);
            } else if menu.is_none() {
                if let Some(previous) = state.previous.take() {
                    window.focus(&previous, cx);
                }
            }
            state.open = menu;
            cx.notify();
        });
    }

    pub(super) fn attach(
        &self,
        row: Div,
        left: f32,
        owner: &AudioToolkitApp,
        menus: &Entity<Self>,
        cx: &gpui::Context<AudioToolkitApp>,
    ) -> Div {
        let Some(menu) = self.open else { return row };
        let backdrop = menus.clone();
        let keys = menus.clone();
        let popup = div()
            .id("title-menu")
            .key_context("TitleMenu")
            .role(gpui::Role::Group)
            .absolute()
            .top(px(TITLE_BAR_HEIGHT - 1.))
            .w(px(208.))
            .flex()
            .flex_col()
            .occlude()
            .track_focus(&self.focus)
            .p(px(4.))
            .rounded(px(THEME.radius.menu))
            .border_1()
            .border_color(rgb(THEME.colors.strong_border))
            .bg(rgb(THEME.colors.raised))
            .shadow_lg()
            .on_mouse_down_out(move |event, window, cx| {
                // Title bar triggers switch menus in their own click handlers.
                if event.position.y >= px(TITLE_BAR_HEIGHT) {
                    Self::set(&backdrop, None, window, cx);
                }
            })
            .on_key_down(move |event, window, cx| {
                match event.keystroke.key.as_str() {
                    "escape" => Self::set(&keys, None, window, cx),
                    "tab" | "down" | "up" => {
                        if event.keystroke.modifiers.shift || event.keystroke.key == "up" {
                            window.focus_prev(cx);
                        } else {
                            window.focus_next(cx);
                        }
                        if !keys.read(cx).focus.contains_focused(window, cx) {
                            Self::set(&keys, None, window, cx);
                        }
                    }
                    _ => {}
                }
                cx.stop_propagation();
            });
        let popup = match menu {
            Menu::Project => popup
                .left(px(left + 73.))
                .child(project(menus, owner.workspace.custom())),
            Menu::Settings => popup
                .right(px(4.))
                .child(settings(menus, &owner.comparison, cx)),
            Menu::Device => popup.right(px(31.)).child(device()),
        };
        row.child(deferred(popup).with_priority(2))
    }
}

fn entry(label: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .h(px(24.))
        .px(px(8.))
        .rounded(px(THEME.radius.control))
        .child(label)
}

fn command(
    label: &'static str,
    callback: impl Fn(&mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    entry(label)
        .debug_selector(|| label.to_owned())
        .id(label)
        .role(gpui::Role::Button)
        .aria_label(label)
        .focusable()
        .tab_stop(true)
        .focus_visible(|style| style.bg(rgb(THEME.colors.hover)))
        .cursor_pointer()
        .hover(|style| style.bg(rgb(THEME.colors.hover)))
        .on_click(move |_, window, cx| callback(window, cx))
}

fn divider() -> Div {
    div()
        .mx(px(3.))
        .my(px(4.))
        .h(px(1.))
        .bg(rgb(THEME.colors.border))
}

fn project(menus: &Entity<Menus>, custom: bool) -> impl IntoElement {
    let action = |label, action: Box<dyn Action>| {
        let menus = menus.clone();
        command(label, move |window, cx| {
            Menus::set(&menus, None, window, cx);
            window.dispatch_action(action.boxed_clone(), cx);
        })
    };
    let disabled = |label| entry(label).opacity(THEME.opacity.disabled_menu);
    div()
        .flex()
        .flex_col()
        .child(action("Rename project", Box::new(super::RenameProject)))
        .child(
            action(super::CAPTURE_LIVE, Box::new(super::CaptureLive))
                .justify_between()
                .child(div().text_color(rgb(THEME.colors.muted)).child("C")),
        )
        .child(disabled("Export selected trace…"))
        .child(divider())
        .children(
            [
                ("Solo selected trace", SoloSelected.boxed_clone()),
                ("Show all traces", ShowAll.boxed_clone()),
                ("Show live only", LiveOnly.boxed_clone()),
                ("Return to latest", super::ReturnToLatest.boxed_clone()),
                (
                    "Maximize / restore pane",
                    super::ToggleMaximize.boxed_clone(),
                ),
                ("Reset layout", super::ResetLayout.boxed_clone()),
            ]
            .map(|(label, callback)| action(label, callback)),
        )
        .when(custom, |list| {
            list.child(action("Remove layout", Box::new(super::RemoveLayout)))
        })
}

fn settings(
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

fn device() -> impl IntoElement {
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
