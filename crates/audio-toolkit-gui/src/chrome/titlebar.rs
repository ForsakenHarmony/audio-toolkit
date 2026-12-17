use super::window_controls;
use audio_toolkit_ui::theme::THEME;

use gpui::{
    div, prelude::*, px, rgb, svg, Context, Div, Entity, Focusable, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, Subscription, Window, WindowControlArea,
};

use super::menus::{Menu, Menus};
use crate::metrics::TITLE_BAR_HEIGHT;
use crate::{workspace::Rename, AudioToolkitApp};
use audio_toolkit_ui::{EditorStyle, InlineEditor};

const CHEVRON: &[u8] = include_bytes!("../../assets/icons/project-down.svg");
const PLUS: &[u8] = include_bytes!("../../assets/icons/plus.svg");
const GEAR: &[u8] = include_bytes!("../../assets/icons/settings.svg");

pub(crate) struct TitleBar {
    pub tabs_focus: gpui::FocusHandle,
    tabs_scroll: gpui::ScrollHandle,
    editing: Option<Editing>,
}

impl TitleBar {
    pub fn new(tabs_focus: gpui::FocusHandle) -> Self {
        Self {
            tabs_focus,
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

impl AudioToolkitApp {
    pub(crate) fn begin_rename(
        &mut self,
        target: Rename,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let project = target == Rename::Project;
        let name = if project {
            &self.workspace.project
        } else {
            self.workspace.name()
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
        self.title.editing = Some(Editing {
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
                window.focus(&this.focus_handle, cx);
            }))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                let key = event.keystroke.key.as_str();
                if matches!(key, "enter" | "escape" | "tab")
                    && this
                        .title
                        .editing
                        .as_ref()
                        .is_some_and(|e| !e.input.read(cx).composing())
                {
                    this.finish_rename(key == "escape", window, cx);
                    window.focus(
                        if project {
                            &this.focus_handle
                        } else {
                            &this.title.tabs_focus
                        },
                        cx,
                    );
                    cx.stop_propagation();
                }
            }))
            .child(edit.input.clone())
    }

    fn finish_rename(&mut self, cancel: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(edit) = self.title.editing.take() {
            self.workspace.rename(
                edit.target,
                if cancel {
                    ""
                } else {
                    edit.input.read(cx).text()
                },
            );
            self.layout_changed(window, cx);
        }
    }

    pub(crate) fn layout_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.picker = None;
        self.resize = None;
        self.title
            .tabs_scroll
            .scroll_to_item(self.workspace.selected());
        window.set_window_title(&self.workspace.title());
        cx.notify();
    }

    pub(crate) fn titlebar(
        &self,
        reserve_controls: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let menus = window.use_state(cx, |_, cx| Menus::new(cx));
        let left = if reserve_controls && !window.is_fullscreen() {
            78.
        } else {
            8.
        };
        let project = match &self.title.editing {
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
                    div()
                        .min_w_0()
                        .truncate()
                        .child(self.workspace.project.clone()),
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
        let row = div()
            .relative()
            .flex()
            .items_center()
            .flex_none()
            .w_full()
            .h(px(TITLE_BAR_HEIGHT))
            .pl(px(left))
            .pr(px(5.))
            .gap(px(4.))
            .text_size(px(THEME.font.title))
            .line_height(px(THEME.font.title_line))
            .text_color(rgb(THEME.colors.text))
            .whitespace_nowrap()
            .bg(rgb(THEME.colors.base))
            .child(
                svg()
                    .data(include_bytes!("../../assets/icons/volt.svg"))
                    .w(px(67.))
                    .h(px(19.))
                    .mr(px(2.))
                    .text_color(rgb(THEME.colors.accent)),
            )
            .child(project)
            .child(
                div()
                    .w(px(1.))
                    .h(px(16.))
                    .ml(px(3.))
                    .mr(px(6.))
                    .bg(rgb(THEME.chrome.title_separator)),
            )
            .child(self.layouts(&menus, cx))
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(
                Menu::Device
                    .trigger(&menus, cx)
                    .h(px(19.))
                    .px(px(7.))
                    .pt(px(1.5))
                    .text_size(px(THEME.font.compact))
                    .text_color(rgb(THEME.chrome.device_text))
                    .bg(rgb(THEME.chrome.device))
                    .child("Scarlett 4i4 · 48 kHz ▾"),
            )
            .child(
                Menu::Settings.trigger(&menus, cx).w(px(23.)).child(
                    svg()
                        .data(GEAR)
                        .size(px(15.))
                        .text_color(rgb(THEME.chrome.settings)),
                ),
            )
            .when(cfg!(target_os = "windows"), |row| {
                row.child(window_controls::WindowsWindowControls::new(px(
                    TITLE_BAR_HEIGHT,
                )))
            });
        menus.read(cx).attach(row, left, self, &menus, cx)
    }

    fn layouts(&self, menus: &Entity<Menus>, cx: &mut Context<Self>) -> impl IntoElement {
        let menus = menus.clone();
        let tabs = div()
            .id("layouts")
            .role(gpui::Role::TabList)
            .aria_label("Workspace layout")
            .tab_stop(true)
            .track_focus(&self.title.tabs_focus)
            .on_mouse_down_out(cx.listener(|this, _, window, cx| {
                if this.title.tabs_focus.is_focused(window) {
                    window.focus(&this.focus_handle, cx);
                }
            }))
            .flex()
            .items_center()
            .min_w_0()
            .overflow_x_scroll()
            .track_scroll(&self.title.tabs_scroll)
            .gap(px(2.))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if this.title.editing.is_some() {
                    return;
                }
                let index = this.workspace.selected();
                let len = this.workspace.names().len();
                let next = match event.keystroke.key.as_str() {
                    "left" => (index + len - 1) % len,
                    "right" => (index + 1) % len,
                    "home" => 0,
                    "end" => len - 1,
                    _ => return,
                };
                this.workspace.select(next);
                this.layout_changed(window, cx);
                cx.stop_propagation();
            }))
            .children(self.workspace.names().enumerate().map(|(index, name)| {
                let active = index == self.workspace.selected();
                if let Some(edit) = &self.title.editing {
                    if active && edit.target != Rename::Project {
                        return self.name_field(edit, cx).into_any_element();
                    }
                }
                div()
                    .id(("layout", index))
                    .role(gpui::Role::Tab)
                    .aria_label(name.to_owned())
                    .aria_selected(active)
                    .when(active, |tab| tab.aria_active_descendant())
                    .debug_selector(move || format!("layout-{index}"))
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(px(21.))
                    .max_w(px(155.))
                    // GPUI rounds each tab's text width up before adding padding.
                    .pl(px(10.75))
                    .pr(px(11.))
                    .pt(px(1.))
                    .rounded(px(THEME.radius.control))
                    .cursor_pointer()
                    .when(active, |tab| {
                        tab.bg(rgb(THEME.colors.selected()))
                            .text_color(rgb(THEME.colors.selected_text()))
                    })
                    .when(!active, |tab| {
                        tab.hover(|s| {
                            s.bg(rgb(THEME.chrome.tab_hover))
                                .text_color(rgb(THEME.colors.emphasis))
                        })
                    })
                    .child(div().min_w_0().truncate().child(name.to_owned()))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            this.finish_rename(false, window, cx);
                            this.workspace.select(index);
                            this.layout_changed(window, cx);
                            if event.click_count == 2 {
                                window.prevent_default();
                                this.begin_rename(Rename::Layout { tab: index }, window, cx);
                            } else {
                                window.focus(&this.title.tabs_focus, cx);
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
            .bg(rgb(THEME.chrome.tabs))
            .text_color(rgb(THEME.chrome.tab_text))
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
                        s.bg(rgb(THEME.chrome.tab_hover))
                            .text_color(rgb(THEME.colors.emphasis))
                    })
                    .pt(px(1.))
                    .child(
                        svg()
                            .data(PLUS)
                            .size(px(14.))
                            .text_color(rgb(THEME.chrome.tab_text)),
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.finish_rename(false, window, cx);
                        let target = this.workspace.duplicate(
                            window.viewport_size().height
                                <= px(crate::metrics::FOLDED_HISTORY_HEIGHT),
                        );
                        this.layout_changed(window, cx);
                        this.begin_rename(target, window, cx);
                    })),
            )
    }
}
