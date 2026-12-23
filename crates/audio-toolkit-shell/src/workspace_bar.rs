use audio_toolkit_theme::THEME;

use gpui::{
    div, prelude::*, px, rgb, svg, Context, Div, Entity, Focusable, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, Subscription, Window,
};

use crate::{
    title_menu::{Menu, Menus},
    Rename, Workspace,
};
use audio_toolkit_tiling::Host;
use audio_toolkit_ui::{EditorStyle, InlineEditor, Navigation};

const CHEVRON: &[u8] = include_bytes!("../assets/project-down.svg");
const PLUS: &[u8] = include_bytes!("../assets/plus.svg");

pub struct TitleBar {
    pub menus: Entity<Menus>,
    pub tabs_focus: gpui::FocusHandle,
    tabs_scroll: gpui::ScrollHandle,
    editing: Option<Editing>,
}

impl TitleBar {
    pub fn new<H: WorkspaceHost>(window: &mut Window, cx: &mut Context<H>) -> Self {
        let menus = cx.new(|cx| Menus::new(window, cx));
        cx.observe(&menus, |_, _, cx| cx.notify()).detach();
        cx.subscribe(
            &menus,
            |host, _, _: &crate::title_menu::DeviceMenuOpened, cx| {
                host.device_menu_opened(cx);
            },
        )
        .detach();
        Self {
            menus,
            tabs_focus: cx.focus_handle().tab_stop(true),
            tabs_scroll: gpui::ScrollHandle::new(),
            editing: None,
        }
    }

    pub fn is_editing(&self) -> bool {
        self.editing.is_some()
    }
}

struct Editing {
    target: Rename,
    input: Entity<InlineEditor>,
    _blur: Subscription,
}

gpui::actions!(chrome, [RenameProject, RemoveLayout]);

/// Applications provide the layouts and commands for their title bar.
pub trait WorkspaceHost: Host {
    fn workspace(&self) -> &Workspace<Self::Pane>;
    fn workspace_mut(&mut self) -> &mut Workspace<Self::Pane>;
    fn title(&self) -> &TitleBar;
    fn title_mut(&mut self) -> &mut TitleBar;

    fn clear_tile_interactions(&mut self) {
        self.tiling_mut().cancel_drag();
        self.dismiss_menu();
    }

    fn device_label(&self) -> Option<gpui::SharedString> {
        None
    }

    fn project_commands(&self, list: Div, _menus: &Entity<Menus>) -> Div {
        list.child(crate::title_menu::divider())
    }

    fn settings_menu(&self, menus: &Entity<Menus>, cx: &Context<Self>) -> impl IntoElement;

    fn device_menu_opened(&mut self, _cx: &mut Context<Self>) {}

    fn device_menu(&self, _window: &Window, _cx: &Context<Self>) -> impl IntoElement {
        div()
    }

    fn bind_workspace_actions(&self, root: Div, cx: &mut Context<Self>) -> Div {
        root.on_action(cx.listener(|this, _: &RenameProject, window, cx| {
            this.begin_rename(Rename::Project, window, cx);
        }))
        .on_action(cx.listener(|this, _: &RemoveLayout, window, cx| {
            if this.workspace().custom()
                && this
                    .title()
                    .editing
                    .as_ref()
                    .is_some_and(|edit| edit.target != Rename::Project)
            {
                this.title_mut().editing = None;
                window.focus(&this.title().tabs_focus, cx);
            }
            this.workspace_mut().remove();
            this.layout_changed(window, cx);
        }))
        .on_action(cx.listener(|this, _: &crate::UndoLayout, _, cx| {
            this.clear_tile_interactions();
            this.tiling_mut().undo();
            cx.notify();
        }))
        .on_action(cx.listener(|this, _: &crate::ResetLayout, _, cx| {
            this.clear_tile_interactions();
            this.tiling_mut().reset();
            cx.notify();
        }))
    }

    fn titlebar(&self, reserve_controls: bool, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let menus = self.title().menus.clone();
        let project = match &self.title().editing {
            Some(edit) if edit.target == Rename::Project => {
                self.name_field(edit, cx).into_any_element()
            }
            _ => Menu::Project
                .trigger(&menus, cx)
                .flex_none()
                .max_w(window.viewport_size().width * 0.32)
                .gap(px(7.))
                .pl(px(7.))
                .pr(px(4.))
                .pt(px(1.5))
                .child(
                    div().min_w_0().truncate().child(
                        self.workspace()
                            .project()
                            .unwrap_or("No project")
                            .to_owned(),
                    ),
                )
                .child(
                    svg()
                        .data(CHEVRON)
                        .flex_none()
                        .w(px(13.))
                        .h(px(14.))
                        .text_color(rgb(THEME.colors.caption)),
                )
                .into_any_element(),
        };
        crate::title_bar(window, reserve_controls, |row, left| {
            let row = row
                .child(project)
                .child(crate::title_bar::title_divider())
                .child(self.layouts(&menus, cx))
                .child(crate::drag_space())
                .child({
                    let device = match self.device_label() {
                        Some(label) => Menu::Device
                            .trigger(&menus, cx)
                            .child(div().min_w_0().truncate().child(label))
                            .child(
                                div()
                                    .debug_selector(|| "audio-device-arrow".into())
                                    .flex_none()
                                    .child(" ▾"),
                            ),
                        None => div()
                            .id("audio-device-status")
                            .flex()
                            .items_center()
                            .rounded(px(THEME.radius.control))
                            .child("No audio device"),
                    };
                    device
                        .h(px(19.))
                        .px(px(7.))
                        .pt(px(1.5))
                        .text_size(px(THEME.font.compact))
                        .text_color(rgb(THEME.colors.text))
                        .bg(rgb(THEME.colors.raised))
                        .flex_none()
                        .max_w(window.viewport_size().width * 0.26)
                })
                .child(
                    Menu::Settings
                        .trigger(&menus, cx)
                        .w(px(23.))
                        .child(crate::title_bar::settings_icon()),
                );
            menus
                .read(cx)
                .attach(
                    row,
                    left,
                    window.viewport_size().height,
                    &menus,
                    |menu| match menu {
                        Menu::Project => {
                            crate::title_menu::project(self, &menus).into_any_element()
                        }
                        Menu::Settings => self.settings_menu(&menus, cx).into_any_element(),
                        Menu::Device => self.device_menu(window, cx).into_any_element(),
                    },
                )
        })
    }
}

impl<H: WorkspaceHost> BarInteractions for H {}

trait BarInteractions: WorkspaceHost {
    fn begin_rename(&mut self, target: Rename, window: &mut Window, cx: &mut Context<Self>) {
        let project = target == Rename::Project;
        let name = if project {
            self.workspace().project().unwrap_or_default()
        } else {
            self.workspace().name()
        };
        let (label, style) = if project {
            (
                "Project name",
                EditorStyle::Text {
                    left: 7.,
                    right: 24.,
                    max_width: gpui::relative(0.32),
                },
            )
        } else {
            (
                "Layout name",
                EditorStyle::Text {
                    left: 11.,
                    right: 11.,
                    max_width: px(155.).into(),
                },
            )
        };
        let input = cx.new(|cx| InlineEditor::new("name-editor", label, name, style, 40, cx));
        let focus = input.read(cx).focus_handle(cx);
        let blur = cx.on_blur(&focus, window, |this, window, cx| {
            this.finish_rename(false, window, cx)
        });
        self.title_mut().editing = Some(Editing {
            target,
            input,
            _blur: blur,
        });
        window.focus(&focus, cx);
        cx.notify();
    }

    fn name_field(&self, edit: &Editing, cx: &mut Context<Self>) -> impl IntoElement {
        let project = edit.target == Rename::Project;
        div()
            .flex_none()
            .on_mouse_down_out(cx.listener(|this, _, window, cx| {
                this.finish_rename(false, window, cx);
                window.focus(this.focus_handle(), cx);
            }))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                let key = event.keystroke.key.as_str();
                if matches!(key, "enter" | "escape" | "tab")
                    && this
                        .title()
                        .editing
                        .as_ref()
                        .is_some_and(|e| !e.input.read(cx).composing())
                {
                    this.finish_rename(key == "escape", window, cx);
                    window.focus(
                        if project {
                            this.focus_handle()
                        } else {
                            &this.title().tabs_focus
                        },
                        cx,
                    );
                    cx.stop_propagation();
                }
            }))
            .child(edit.input.clone())
    }

    fn finish_rename(&mut self, cancel: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(edit) = self.title_mut().editing.take() {
            if cancel {
                self.workspace_mut().cancel_rename(edit.target);
            } else {
                self.workspace_mut()
                    .rename(edit.target, edit.input.read(cx).text());
            }
            self.layout_changed(window, cx);
        }
    }

    fn layout_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clear_tile_interactions();
        self.title()
            .tabs_scroll
            .scroll_to_item(self.workspace().selected());
        window.set_window_title(&self.workspace().title());
        cx.notify();
    }

    fn layouts(&self, menus: &Entity<Menus>, cx: &mut Context<Self>) -> impl IntoElement {
        let menus = menus.clone();
        let tabs = div()
            .id("layouts")
            .role(gpui::Role::TabList)
            .aria_label("Workspace layout")
            .track_focus(&self.title().tabs_focus)
            .on_mouse_down_out(cx.listener(|this, _, window, cx| {
                if this.title().tabs_focus.is_focused(window) {
                    window.focus(this.focus_handle(), cx);
                }
            }))
            .flex()
            .items_center()
            .min_w_0()
            .overflow_x_scroll()
            .track_scroll(&self.title().tabs_scroll)
            .gap(px(2.))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if this.title().editing.is_some() {
                    return;
                }
                let Some(next) = Navigation::Tabs.next_highlight(
                    &event.keystroke.key,
                    Some(this.workspace().selected()),
                    this.workspace().names().len(),
                ) else {
                    return;
                };
                this.workspace_mut().select(next);
                this.layout_changed(window, cx);
                cx.stop_propagation();
            }))
            .children(self.workspace().names().enumerate().map(|(index, name)| {
                let active = index == self.workspace().selected();
                if let Some(edit) = &self.title().editing {
                    if active && edit.target != Rename::Project {
                        return self.name_field(edit, cx).into_any_element();
                    }
                }
                crate::title_bar::layout_label(name, active)
                    .id(("layout", index))
                    .cursor_pointer()
                    .when(!active, |tab| {
                        tab.hover(|s| {
                            s.bg(rgb(THEME.colors.raised))
                                .text_color(rgb(THEME.colors.emphasis))
                        })
                    })
                    .role(gpui::Role::Tab)
                    .aria_label(name.to_owned())
                    .aria_selected(active)
                    .when(active, |tab| tab.aria_active_descendant())
                    .debug_selector(move || format!("layout-{index}"))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            this.finish_rename(false, window, cx);
                            this.workspace_mut().select(index);
                            this.layout_changed(window, cx);
                            if event.click_count == 2 {
                                window.prevent_default();
                                this.begin_rename(this.workspace().layout_rename(), window, cx);
                            } else {
                                window.focus(&this.title().tabs_focus, cx);
                            }
                        }),
                    )
                    .into_any_element()
            }));
        div()
            .flex()
            .min_w_0()
            .items_center()
            .gap(px(2.))
            .rounded(px(THEME.radius.control))
            .bg(rgb(THEME.colors.subtle))
            .text_color(rgb(THEME.colors.caption))
            .capture_any_mouse_down(move |_, window, cx| {
                if menus.read(cx).open() {
                    Menus::set(&menus, None, window, cx);
                }
            })
            .child(tabs)
            .child(
                div()
                    .id("add-layout")
                    .role(gpui::Role::Button)
                    .aria_label("Duplicate layout")
                    .focusable()
                    .tab_stop(true)
                    .focus_visible(|s| s.bg(rgb(THEME.colors.selected())))
                    .debug_selector(|| "add-layout".into())
                    .flex()
                    .flex_none()
                    .justify_center()
                    .items_center()
                    .w(px(23.))
                    .h(px(21.))
                    .rounded(px(THEME.radius.control))
                    .cursor_pointer()
                    .hover(|s| {
                        s.bg(rgb(THEME.colors.raised))
                            .text_color(rgb(THEME.colors.emphasis))
                    })
                    .pt(px(1.))
                    .child(
                        svg()
                            .data(PLUS)
                            .size(px(14.))
                            .text_color(rgb(THEME.colors.caption)),
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.finish_rename(false, window, cx);
                        let target = this
                            .workspace_mut()
                            .duplicate(window.viewport_size().height.into());
                        this.layout_changed(window, cx);
                        this.begin_rename(target, window, cx);
                    })),
            )
    }
}
