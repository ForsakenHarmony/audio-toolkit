mod settings;
pub(super) use settings::dialog;
pub use settings::AudioSetup;

use crate::TITLE_BAR_HEIGHT;
use audio_toolkit_theme::{ui, THEME};
use audio_toolkit_ui::{menu_row, menu_surface};
use gpui::{
    deferred, div, prelude::*, rgb, Action, App, Div, Entity, FocusHandle, Stateful, Window,
};

const POPUP_PRIORITY: usize = 2;
/// Lists opened inside a title menu must paint above the menu and its backdrop.
pub const DROPDOWN_PRIORITY: usize = POPUP_PRIORITY + 1;

#[derive(Clone, Copy, PartialEq)]
pub enum Menu {
    Project,
    Settings,
    AudioSettings,
    Device,
}

pub struct Menus {
    open: Option<Menu>,
    focus: FocusHandle,
    settings_tabs: FocusHandle,
    settings_done: FocusHandle,
    previous: Option<FocusHandle>,
}

pub(super) struct DeviceMenuOpened;
impl gpui::EventEmitter<DeviceMenuOpened> for Menus {}

impl Menu {
    pub(super) fn trigger(self, menus: &Entity<Menus>, cx: &App) -> Stateful<Div> {
        let current = menus.read(cx).open;
        let open = current == Some(self)
            || (self == Self::Settings && current == Some(Self::AudioSettings));
        let menus = menus.clone();
        let (name, label) = match self {
            Self::Project => ("project-menu", "Project menu"),
            Self::Settings | Self::AudioSettings => ("settings", "Settings"),
            Self::Device => ("audio-device", "Audio device"),
        };
        div()
            .debug_selector(|| name.to_owned())
            .id(name)
            // Let the trigger toggle or switch menus without dismissing on press.
            .occlude()
            .role(gpui::Role::Button)
            .aria_label(label)
            .aria_expanded(open)
            .focusable()
            .tab_stop(true)
            .focus_visible(|style| style.bg(rgb(THEME.colors.hover)))
            .flex()
            .items_center()
            .justify_center()
            .h(ui(21.))
            .rounded(ui(THEME.radius.control))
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
                    window.dispatch_action(Box::new(crate::workspace_bar::RenameProject), cx);
                } else {
                    Menus::set(&menus, (!open).then_some(self), window, cx);
                }
            })
    }
}

impl Menus {
    pub(super) fn new(cx: &mut gpui::Context<Self>) -> Self {
        Self {
            open: None,
            focus: cx.focus_handle(),
            settings_tabs: cx.focus_handle().tab_stop(true),
            settings_done: cx.focus_handle().tab_stop(true),
            previous: None,
        }
    }

    pub(super) fn settings_open(&self) -> bool {
        matches!(self.open, Some(Menu::Settings | Menu::AudioSettings))
    }

    pub fn set(menus: &Entity<Self>, menu: Option<Menu>, window: &mut Window, cx: &mut App) {
        menus.update(cx, |state, cx| {
            if matches!(menu, Some(Menu::Device | Menu::AudioSettings)) {
                cx.emit(DeviceMenuOpened);
            }
            if menu.is_some() {
                if state.open.is_none() {
                    state.previous = window.focused(cx);
                }
                if state.settings_open()
                    && matches!(menu, Some(Menu::Settings | Menu::AudioSettings))
                {
                    window.focus(&state.settings_tabs, cx);
                } else {
                    window.focus(&state.focus, cx);
                }
            } else if let Some(previous) = state.previous.take() {
                window.focus(&previous, cx);
            }
            state.open = menu;
            cx.notify();
        });
    }

    pub(super) fn attach(
        &self,
        row: Div,
        left: f32,
        height: f32,
        menus: &Entity<Self>,
        content: impl FnOnce(Menu) -> gpui::AnyElement,
    ) -> Div {
        let Some(menu) = self.open else { return row };
        let title = menus.clone();
        let row = row.capture_any_mouse_down(move |_, window, cx| {
            Self::set(&title, None, window, cx);
        });
        let backdrop = menus.clone();
        let keys = menus.clone();
        let dialog = matches!(menu, Menu::Settings | Menu::AudioSettings);
        let popup = menu_surface()
            .when(dialog, |s| s.p_0().bg(rgb(THEME.colors.panel)))
            .when(!dialog, |s| s.absolute().top(ui(TITLE_BAR_HEIGHT - 1.)))
            .id("title-menu")
            .debug_selector(|| "title-menu".into())
            .key_context("TitleMenu")
            .role(if dialog {
                gpui::Role::Dialog
            } else {
                gpui::Role::Group
            })
            .aria_label(if dialog { "Settings" } else { "Menu" })
            .min_w(ui(176.))
            .track_focus(&self.focus)
            .on_key_down(move |event, window, cx| {
                match event.keystroke.key.as_str() {
                    "escape" => Self::set(&keys, None, window, cx),
                    "tab" | "down" | "up" => {
                        let back = event.keystroke.modifiers.shift || event.keystroke.key == "up";
                        let menus = keys.read(cx);
                        if dialog
                            && back
                            && (menus.settings_tabs.is_focused(window)
                                || menus.focus.is_focused(window))
                        {
                            window.focus(&menus.settings_done.clone(), cx);
                        } else if dialog && !back && menus.settings_done.is_focused(window) {
                            window.focus(&menus.settings_tabs.clone(), cx);
                        } else {
                            audio_toolkit_ui::tab_focus(back, window, cx);
                        }
                        if !keys.read(cx).focus.contains_focused(window, cx) {
                            Self::set(&keys, None, window, cx);
                        }
                    }
                    _ => {}
                }
                cx.stop_propagation();
            });
        let popup = popup.child(content(menu));
        let popup = match menu {
            Menu::Project => popup.left(ui(left)).into_any_element(),
            Menu::Device => popup.right(ui(31.)).into_any_element(),
            Menu::Settings | Menu::AudioSettings => div()
                .absolute()
                .left_0()
                .top_0()
                .w_full()
                .h(ui(height))
                .flex()
                .items_center()
                .justify_center()
                .child(popup)
                .into_any_element(),
        };
        // The popup and any nested dropdowns occlude this area, including
        // options that extend past the popup's own bounds.
        let outside = div()
            .absolute()
            .left_0()
            .top(ui(TITLE_BAR_HEIGHT))
            .w_full()
            .h(ui(height - TITLE_BAR_HEIGHT))
            .capture_any_mouse_down(move |_, window, cx| Self::set(&backdrop, None, window, cx));
        row.child(deferred(outside).with_priority(POPUP_PRIORITY))
            .child(deferred(popup).with_priority(POPUP_PRIORITY))
    }
}

pub fn entry(label: &'static str) -> Div {
    menu_row().child(label)
}

pub fn disabled_command(label: &'static str) -> Stateful<Div> {
    entry(label)
        .id(label)
        .role(gpui::Role::Button)
        .aria_label(label)
        .aria_disabled(true)
        .opacity(THEME.opacity.disabled_menu)
}

pub fn command(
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

pub fn divider() -> Div {
    div()
        .mx(ui(3.))
        .my(ui(2.))
        .h(ui(1.))
        .bg(rgb(THEME.colors.border))
}

pub fn action(menus: &Entity<Menus>, label: &'static str, action: impl Action) -> Stateful<Div> {
    let menus = menus.clone();
    command(label, move |window, cx| {
        Menus::set(&menus, None, window, cx);
        window.dispatch_action(action.boxed_clone(), cx);
    })
}

pub(super) fn project(host: &impl crate::WorkspaceHost, menus: &Entity<Menus>, cx: &App) -> Div {
    use crate::workspace_bar::{RemoveLayout, RenameProject};

    let workspace = host.workspace();
    let name = if workspace.project().is_some() {
        "Rename project"
    } else {
        "New project…"
    };
    let list = div()
        .flex()
        .flex_col()
        .child(action(menus, name, RenameProject));
    let undo = if host.project_undo_next() {
        if host.project_editable() {
            action(menus, "Undo project change", crate::Undo)
        } else {
            disabled_command("Undo project change")
        }
    } else if workspace.tiling().can_undo() {
        action(menus, "Undo layout change", crate::Undo)
    } else {
        disabled_command("Undo layout change")
    };
    host.project_commands(list, menus, cx)
        .child(divider())
        .child(undo)
        .child(action(menus, "Reset layout", crate::ResetLayout))
        .when(workspace.custom(), |list| {
            list.child(action(menus, "Remove layout", RemoveLayout))
        })
}
