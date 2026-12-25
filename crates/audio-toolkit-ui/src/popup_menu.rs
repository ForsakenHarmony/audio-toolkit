//! Anchored action menus. Each open menu owns its focus and keyboard selection.
use crate::Navigation;
use audio_toolkit_theme::{ui, THEME};
use gpui::{
    anchored, deferred, div, prelude::*, px, rgb, svg, App, Context, Div, FocusHandle,
    KeyDownEvent, MouseButton, Pixels, Point, Role, Stateful, Window,
};

pub fn menu_surface() -> Div {
    div()
        .flex()
        .flex_col()
        .gap(ui(1.))
        .occlude()
        .p(ui(2.))
        .rounded(ui(THEME.radius.menu))
        .border_1()
        .border_color(rgb(THEME.colors.strong_border))
        .bg(rgb(THEME.colors.raised))
        .text_size(ui(THEME.font.body))
        .line_height(ui(THEME.font.body_line))
        .text_color(rgb(THEME.colors.text))
        .whitespace_nowrap()
        .shadow_lg()
}

pub fn menu_row() -> Div {
    div()
        .flex()
        .items_center()
        .h(ui(18.))
        .px(ui(6.))
        .gap(ui(5.))
        .rounded(ui(THEME.radius.small))
}

pub fn menu_chevron(active: bool) -> impl IntoElement {
    svg()
        .data(include_bytes!("../assets/field-down.svg"))
        .size(ui(9.))
        .flex_none()
        .text_color(rgb(if active {
            THEME.colors.accent
        } else {
            THEME.colors.muted
        }))
}

/// A header button opens its menu on press. The outside-press handler dismisses
/// an already open menu before the trigger's mouse-up event.
pub fn menu_trigger<T: 'static>(
    button: Stateful<Div>,
    label: String,
    open: bool,
    show: impl Fn(&mut T, bool, &mut Window, &mut Context<T>) + Clone + 'static,
    cx: &mut Context<T>,
) -> Stateful<Div> {
    let press = show.clone();
    let click = show.clone();
    button
        .role(Role::Button)
        .aria_label(label)
        .aria_expanded(open)
        .focusable()
        .tab_stop(true)
        .focus_visible(|s| s.bg(rgb(THEME.colors.selected())))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(THEME.colors.hover)))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
                if !open {
                    press(this, false, window, cx);
                }
            }),
        )
        .on_click(
            cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                if event.is_keyboard() {
                    click(this, true, window, cx);
                }
            }),
        )
        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
            if matches!(event.keystroke.key.as_str(), "enter" | "down" | "space") {
                show(this, true, window, cx);
                cx.stop_propagation();
                window.prevent_default();
            }
        }))
}

pub struct MenuItem<A> {
    label: gpui::SharedString,
    action: A,
    icon: Option<&'static [u8]>,
    shortcut: Option<&'static str>,
    separator: bool,
    selector: String,
}

impl<A> MenuItem<A> {
    pub fn new(label: impl Into<gpui::SharedString>, action: A) -> Self {
        let label = label.into();
        Self {
            label: label.clone(),
            action,
            icon: None,
            shortcut: None,
            separator: false,
            selector: label.to_string(),
        }
    }

    pub fn icon(mut self, icon: &'static [u8]) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn shortcut(mut self, key: &'static str) -> Self {
        self.shortcut = Some(key);
        self
    }

    pub fn separator_before(mut self) -> Self {
        self.separator = true;
        self
    }

    pub fn selector(mut self, selector: String) -> Self {
        self.selector = selector;
        self
    }
}

type Finish<A> = Box<dyn Fn(&Option<A>, &mut Window, &mut App)>;

pub struct MenuSpec<A> {
    pub label: &'static str,
    pub width: f32,
    pub items: Vec<MenuItem<A>>,
    pub highlighted: Option<usize>,
}

pub struct PopupMenu<A> {
    spec: MenuSpec<A>,
    focus: FocusHandle,
    finish: Finish<A>,
    scroll: gpui::ScrollHandle,
}

impl<A: Copy + 'static> PopupMenu<A> {
    pub fn new(
        spec: MenuSpec<A>,
        finish: impl Fn(&Option<A>, &mut Window, &mut App) + 'static,
        cx: &mut App,
    ) -> Self {
        assert!(
            !spec.items.is_empty(),
            "a popup menu needs at least one action"
        );
        assert!(spec.highlighted.is_none_or(|i| i < spec.items.len()));
        Self {
            spec,
            focus: cx.focus_handle(),
            finish: Box::new(finish),
            scroll: gpui::ScrollHandle::new(),
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let key = event.keystroke.key.as_str();
        let count = self.spec.items.len();
        match key {
            "escape" | "tab" => (self.finish)(&None, window, cx),
            "enter" | "space" => {
                let action = self.spec.items[self.spec.highlighted.unwrap_or(0)].action;
                (self.finish)(&Some(action), window, cx);
            }
            _ => {
                let Some(index) =
                    Navigation::Menu.next_highlight(key, self.spec.highlighted, count)
                else {
                    return;
                };
                self.spec.highlighted = Some(index);
                self.scroll.scroll_to_item(index);
                cx.notify();
            }
        }
        window.prevent_default();
    }
}

impl<A: 'static> gpui::Focusable for PopupMenu<A> {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl<A: Copy + 'static> Render for PopupMenu<A> {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        menu_surface()
            .debug_selector(|| "popup-menu".into())
            .id(self.spec.label)
            .role(Role::Menu)
            .aria_label(self.spec.label)
            .w(ui(self.spec.width))
            .max_h(ui(320.))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .track_focus(&self.focus)
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .on_mouse_down_out(cx.listener(|this, _, window, cx| {
                (this.finish)(&None, window, cx);
            }))
            .on_key_down(cx.listener(Self::key_down))
            .children(self.spec.items.iter().enumerate().map(|(index, item)| {
                let selector = item.selector.clone();
                let action = item.action;
                let row = menu_row()
                    .id(("action", index))
                    .debug_selector(move || selector)
                    .role(Role::MenuItem)
                    .aria_label(item.label.clone())
                    .when(self.spec.highlighted == Some(index), |s| {
                        s.aria_active_descendant().bg(rgb(THEME.colors.selected()))
                    })
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(THEME.colors.hover)))
                    .when_some(item.icon, |s, icon| {
                        s.child(
                            svg()
                                .data(icon)
                                .size(ui(13.))
                                .text_color(rgb(THEME.colors.muted)),
                        )
                    })
                    .child(div().min_w_0().truncate().child(item.label.clone()))
                    .when_some(item.shortcut, |s, key| {
                        s.aria_keyshortcuts(key).child(
                            div()
                                .ml_auto()
                                .text_color(rgb(THEME.colors.muted))
                                .text_size(ui(THEME.font.small))
                                .child(key),
                        )
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        (this.finish)(&Some(action), window, cx);
                    }));
                div()
                    .flex_none()
                    .when(item.separator, |s| {
                        s.child(div().my(ui(3.)).h(ui(1.)).bg(rgb(THEME.colors.border)))
                    })
                    .child(row)
            }))
    }
}

/// Place the existing focused menu at the trigger's current window position.
pub fn popup_at(position: Point<Pixels>, menu: impl IntoElement) -> impl IntoElement {
    deferred(
        anchored()
            .position(position)
            .snap_to_window_with_margin(px(4.))
            .child(menu),
    )
}
