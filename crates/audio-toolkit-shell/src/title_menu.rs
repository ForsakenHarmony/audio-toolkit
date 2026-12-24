use crate::TITLE_BAR_HEIGHT;
use audio_toolkit_theme::THEME;
use audio_toolkit_ui::{menu_row, menu_surface};
use gpui::{
    deferred, div, prelude::*, px, rgb, Action, App, Div, Entity, FocusHandle, Stateful, Window,
};

const POPUP_PRIORITY: usize = 2;
/// Lists opened inside a title menu must paint above the menu and its backdrop.
pub const DROPDOWN_PRIORITY: usize = POPUP_PRIORITY + 1;

#[derive(Clone, Copy, PartialEq)]
pub enum Menu {
    Project,
    Settings,
    Device,
}

pub struct Menus {
    open: Option<Menu>,
    focus: FocusHandle,
    previous: Option<FocusHandle>,
}

pub(super) struct DeviceMenuOpened;
impl gpui::EventEmitter<DeviceMenuOpened> for Menus {}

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
                    window.dispatch_action(Box::new(crate::workspace_bar::RenameProject), cx);
                } else {
                    Menus::set(&menus, (!open).then_some(self), window, cx);
                }
            })
    }
}

impl Menus {
    pub(super) fn new(window: &mut Window, cx: &mut gpui::Context<Self>) -> Self {
        crate::observe_window_resize(window, cx, |this, window, cx| {
            if this.open.take().is_some() {
                if let Some(previous) = this.previous.take() {
                    window.focus(&previous, cx);
                }
                cx.notify();
            }
        })
        .detach();
        Self {
            open: None,
            focus: cx.focus_handle(),
            previous: None,
        }
    }

    pub fn set(menus: &Entity<Self>, menu: Option<Menu>, window: &mut Window, cx: &mut App) {
        menus.update(cx, |state, cx| {
            if menu == Some(Menu::Device) {
                cx.emit(DeviceMenuOpened);
            }
            if menu.is_some() {
                if state.open.is_none() {
                    state.previous = window.focused(cx);
                }
                window.focus(&state.focus, cx);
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
        height: gpui::Pixels,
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
        let popup = menu_surface()
            .id("title-menu")
            .debug_selector(|| "title-menu".into())
            .key_context("TitleMenu")
            .role(gpui::Role::Group)
            .absolute()
            .top(px(TITLE_BAR_HEIGHT - 1.))
            .min_w(px(176.))
            .track_focus(&self.focus)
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
            Menu::Project => popup.left(px(left)),
            Menu::Settings => popup.right(px(4.)),
            Menu::Device => popup.right(px(31.)),
        }
        .child(content(menu));
        // The popup and any nested dropdowns occlude this area, including
        // options that extend past the popup's own bounds.
        let outside = div()
            .absolute()
            .left_0()
            .top(px(TITLE_BAR_HEIGHT))
            .w_full()
            .h(height - px(TITLE_BAR_HEIGHT))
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

pub fn device_command(menus: &Entity<Menus>) -> Stateful<Div> {
    let menus = menus.clone();
    command("Audio device…", move |window, cx| {
        Menus::set(&menus, Some(Menu::Device), window, cx);
    })
}

pub fn divider() -> Div {
    div()
        .mx(px(3.))
        .my(px(2.))
        .h(px(1.))
        .bg(rgb(THEME.colors.border))
}

pub fn action(menus: &Entity<Menus>, label: &'static str, action: impl Action) -> Stateful<Div> {
    let menus = menus.clone();
    command(label, move |window, cx| {
        Menus::set(&menus, None, window, cx);
        window.dispatch_action(action.boxed_clone(), cx);
    })
}

pub(super) fn project(host: &impl crate::WorkspaceHost, menus: &Entity<Menus>) -> Div {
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
    let undo = if workspace.tiling().can_undo() {
        action(menus, "Undo layout change", crate::UndoLayout)
    } else {
        disabled_command("Undo layout change")
    };
    host.project_commands(list, menus)
        .child(divider())
        .child(undo)
        .child(action(menus, "Reset layout", crate::ResetLayout))
        .when(workspace.custom(), |list| {
            list.child(action(menus, "Remove layout", RemoveLayout))
        })
}
