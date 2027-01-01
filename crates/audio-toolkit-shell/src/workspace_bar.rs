use audio_toolkit_theme::{ui, THEME};

use gpui::{
    div, prelude::*, rgb, svg, Context, Div, Entity, Focusable, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, Subscription, Window,
};

use crate::{
    title_menu::{Menu, Menus},
    Rename, Workspace,
};
use audio_toolkit_tiling::Host;
use audio_toolkit_ui::{menu_chevron, EditorStyle, InlineEditor, Navigation};

const PLUS: &[u8] = include_bytes!("../assets/plus.svg");

pub struct TitleBar {
    pub menus: Entity<Menus>,
    pub tabs_focus: gpui::FocusHandle,
    tabs_scroll: gpui::ScrollHandle,
    editing: Option<Editing>,
    pub(crate) scale_menu: Option<audio_toolkit_ui::OpenDropdown>,
    pub show_shortcuts: bool,
}

impl TitleBar {
    pub fn new<H: WorkspaceHost>(cx: &mut Context<H>) -> Self {
        let menus = cx.new(Menus::new);
        cx.observe(&menus, |host, _, cx| {
            host.title_mut().scale_menu = None;
            cx.notify()
        })
        .detach();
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
            scale_menu: None,
            show_shortcuts: true,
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

gpui::actions!(
    chrome,
    [RenameProject, RemoveLayout, OpenSettings, ResetLayout]
);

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

    /// Global project edits share shortcuts with the active layout's local history.
    fn project_history(&self) -> audio_toolkit_tiling::HistoryState {
        Default::default()
    }
    fn project_editable(&self) -> bool {
        true
    }

    fn project_undo_next(&self) -> bool {
        self.project_history().undo > self.tiling().history().undo
    }

    fn undo_project(&mut self) {}
    fn redo_project(&mut self) {}

    fn project_renamed(&mut self, _cx: &mut Context<Self>) {}

    fn project_commands(&self, list: Div, _menus: &Entity<Menus>, _cx: &gpui::App) -> Div {
        list
    }

    fn plot_settings(&self, _form: &audio_toolkit_ui::Form, _cx: &Context<Self>) -> Option<Div> {
        None
    }

    fn device_menu_opened(&mut self, _cx: &mut Context<Self>) {}

    fn audio_setup(
        &self,
        form: &audio_toolkit_ui::Form,
        cx: &Context<Self>,
    ) -> crate::title_menu::AudioSetup;

    /// Finish an inline edit before Settings saves the focus target for dismissal.
    /// A rejected commit keeps focus in the editor for correction or Escape.
    fn editor_container(
        input: &Entity<InlineEditor>,
        cx: &mut Context<Self>,
        commit: impl Fn(&mut Self, &mut Window, &mut Context<Self>) -> bool + Copy + 'static,
    ) -> Div {
        let finish = move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
            if commit(this, window, cx) {
                window.focus(this.focus_handle(), cx);
                true
            } else {
                window.prevent_default();
                cx.stop_propagation();
                false
            }
        };
        let form_field = input.read(cx).is_form_field();
        let outside = cx.listener(move |this, event: &MouseDownEvent, window, cx| {
            if form_field && window.default_prevented() {
                return;
            }
            // Opening a wrapped value can move a different control under the
            // pointer. The rest of the double-click belongs to the field.
            if form_field && event.button == MouseButton::Left && event.click_count > 1 {
                window.prevent_default();
                cx.stop_propagation();
                return;
            }
            finish(this, window, cx);
        });
        // GPUI's on_mouse_down_out includes the part of a scrolled editor
        // hidden behind other panes. Only presses on visible text stay inside.
        let probe = gpui::canvas(
            |bounds, window, _| window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal),
            move |_, hitbox, window, _| {
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase == gpui::DispatchPhase::Capture
                        && !window.has_active_prompt()
                        && !hitbox.is_hovered_at(event.position, window)
                    {
                        outside(event, window, cx);
                    }
                });
            },
        )
        .absolute()
        .inset_0();
        div()
            .child(probe)
            .child(input.clone())
            .on_action(cx.listener(move |this, _: &OpenSettings, window, cx| {
                if finish(this, window, cx) {
                    cx.propagate();
                }
            }))
    }

    /// GPUI restores focus after an in-window prompt. Keep the edit pending
    /// so validation cannot take focus back from the prompt.
    fn on_name_blur(
        focus: &gpui::FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
        commit: fn(&mut Self, &mut Window, &mut Context<Self>),
    ) -> Subscription {
        cx.on_blur(focus, window, move |this, window, cx| {
            if !window.has_active_prompt() {
                commit(this, window, cx);
            }
        })
    }

    /// Single-line names commit on blur, Enter or Tab. Escape cancels the edit.
    fn name_input(
        input: &Entity<InlineEditor>,
        return_focus: &gpui::FocusHandle,
        finish: fn(&mut Self, bool, &mut Window, &mut Context<Self>) -> bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let focus = return_focus.clone();
        let editor = input.clone();
        Self::editor_container(input, cx, move |this, window, cx| {
            finish(this, false, window, cx)
        })
        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
            let key = event.keystroke.key.as_str();
            if matches!(key, "enter" | "escape" | "tab") && !editor.read(cx).composing() {
                let repeating_tab = key == "tab" && event.is_held;
                if !repeating_tab && finish(this, key == "escape", window, cx) {
                    if key == "tab" && editor.read(cx).is_form_field() {
                        audio_toolkit_ui::tab_focus(event.keystroke.modifiers.shift, window, cx);
                    } else {
                        window.focus(&focus, cx);
                    }
                }
                window.prevent_default();
                cx.stop_propagation();
            } else if matches!(key, "up" | "down") {
                cx.stop_propagation();
            }
        }))
    }

    fn bind_workspace_actions(&self, root: Div, cx: &mut Context<Self>) -> Div {
        root.on_action(cx.listener(|this, _: &OpenSettings, window, cx| {
            if !this.title().menus.read(cx).settings_open() {
                this.clear_tile_interactions();
                Menus::set(&this.title().menus, Some(Menu::Settings), window, cx);
            }
        }))
        .on_action(cx.listener(|this, _: &RenameProject, window, cx| {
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
    }

    /// Install layout commands only when the workspace owns the keyboard.
    fn bind_layout_actions(&self, root: Div, cx: &mut Context<Self>) -> Div {
        if self.title().menus.read(cx).settings_open() {
            return root;
        }
        let project = self.project_history();
        let layout = self.tiling().history();
        let project_redo = project.redo_after(self.workspace().last_layout_edit());
        let layout_redo = layout.redo_after(project.last_edit);
        let redo_project = project_redo > layout_redo;
        let undo_project = self.project_undo_next();
        let can_redo = if redo_project {
            self.project_editable()
        } else {
            layout_redo.is_some()
        };
        let can_undo = if undo_project {
            self.project_editable()
        } else {
            layout.undo.is_some()
        };
        root.when(can_redo, |root| {
            root.on_action(cx.listener(move |this, _: &crate::Redo, _, cx| {
                this.clear_tile_interactions();
                if redo_project {
                    this.redo_project();
                } else {
                    this.tiling_mut().redo();
                }
                cx.notify();
            }))
        })
        .when(can_undo, |root| {
            root.on_action(cx.listener(move |this, _: &crate::Undo, _, cx| {
                this.clear_tile_interactions();
                if undo_project {
                    this.undo_project();
                } else {
                    this.tiling_mut().undo();
                }
                cx.notify();
            }))
        })
        .on_action(cx.listener(|this, _: &ResetLayout, _, cx| {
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
                .gap(ui(4.))
                .pl(ui(7.))
                .pr(ui(4.))
                .pt(ui(1.5))
                .child(
                    div().min_w_0().truncate().child(
                        self.workspace()
                            .project_label()
                            .unwrap_or("No project")
                            .to_owned(),
                    ),
                )
                .child(menu_chevron(false))
                .into_any_element(),
        };
        crate::title_bar(window, reserve_controls, |row, left| {
            let row = row
                .child(project)
                .child(crate::title_bar::title_divider())
                .child(self.layouts(cx))
                .child(crate::drag_space())
                .child({
                    let device = match self.device_label() {
                        Some(label) => Menu::Device
                            .trigger(&menus, cx)
                            .gap(ui(4.))
                            .child(div().min_w_0().truncate().child(label))
                            .child(
                                div()
                                    .debug_selector(|| "audio-device-arrow".into())
                                    .flex_none()
                                    .child(menu_chevron(false)),
                            ),
                        None => div()
                            .id("audio-device-status")
                            .flex()
                            .items_center()
                            .rounded(ui(THEME.radius.control))
                            .child("No audio device"),
                    };
                    device
                        .h(ui(19.))
                        .px(ui(7.))
                        .pt(ui(1.5))
                        .text_size(ui(THEME.font.compact))
                        .text_color(rgb(THEME.colors.text))
                        .bg(rgb(THEME.colors.raised))
                        .flex_none()
                        .max_w(window.viewport_size().width * 0.26)
                })
                .child(
                    Menu::Settings
                        .trigger(&menus, cx)
                        .w(ui(23.))
                        .child(crate::title_bar::settings_icon()),
                );
            menus.read(cx).attach(
                row,
                left,
                f32::from(window.viewport_size().height)
                    / audio_toolkit_theme::interface_scale(window),
                &menus,
                |menu| match menu {
                    Menu::Project => {
                        crate::title_menu::project(self, &menus, cx).into_any_element()
                    }
                    Menu::Settings | Menu::AudioSettings => {
                        crate::title_menu::dialog(self, menu, window, cx).into_any_element()
                    }
                    Menu::Device => {
                        let form = audio_toolkit_ui::Form::for_window(window);
                        self.audio_setup(&form, cx)
                            .dropdown(&form, window)
                            .into_any_element()
                    }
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
                    right: 17.,
                    max_width: gpui::relative(0.32),
                },
            )
        } else {
            (
                "Layout name",
                EditorStyle::Text {
                    left: 11.,
                    right: 11.,
                    max_width: ui(155.).into(),
                },
            )
        };
        let input = cx.new(|cx| InlineEditor::new("name-editor", label, name, style, 40, cx));
        let focus = input.read(cx).focus_handle(cx);
        let blur = Self::on_name_blur(&focus, window, cx, |this, window, cx| {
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
        let focus = if project {
            self.focus_handle()
        } else {
            &self.title().tabs_focus
        };
        Self::name_input(
            &edit.input,
            focus,
            |this, cancel, window, cx| {
                this.finish_rename(cancel, window, cx);
                true
            },
            cx,
        )
        .flex_none()
    }

    fn finish_rename(&mut self, cancel: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(edit) = self.title_mut().editing.take() {
            if cancel {
                self.workspace_mut().cancel_rename(edit.target);
            } else {
                let project = edit.target == Rename::Project;
                self.workspace_mut()
                    .rename(edit.target, edit.input.read(cx).text());
                if project {
                    self.project_renamed(cx);
                }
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

    fn layouts(&self, cx: &mut Context<Self>) -> impl IntoElement {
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
            .gap(ui(2.))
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
            .gap(ui(2.))
            .rounded(ui(THEME.radius.control))
            .bg(rgb(THEME.colors.subtle))
            .text_color(rgb(THEME.colors.caption))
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
                    .w(ui(23.))
                    .h(ui(21.))
                    .rounded(ui(THEME.radius.control))
                    .cursor_pointer()
                    .hover(|s| {
                        s.bg(rgb(THEME.colors.raised))
                            .text_color(rgb(THEME.colors.emphasis))
                    })
                    .pt(ui(1.))
                    .child(
                        svg()
                            .data(PLUS)
                            .size(ui(14.))
                            .text_color(rgb(THEME.colors.caption)),
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.finish_rename(false, window, cx);
                        let target = this.workspace_mut().duplicate(
                            (window.viewport_size().height
                                / audio_toolkit_theme::interface_scale(window))
                            .into(),
                        );
                        this.layout_changed(window, cx);
                        this.begin_rename(target, window, cx);
                    })),
            )
    }
}
