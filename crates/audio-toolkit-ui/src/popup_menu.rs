//! Anchored action menus. Each open menu owns its focus and keyboard selection.
use crate::{dropdown::next_highlight, theme::THEME};
use gpui::{
    anchored, deferred, div, prelude::*, px, rgb, svg, App, Context, Div, FocusHandle,
    KeyDownEvent, MouseButton, Pixels, Point, Role, Stateful, Window,
};

/// A header button opens its menu on press. The outside-press handler dismisses
/// an already open menu before the trigger's mouse-up event.
pub fn menu_trigger<T: 'static>(
    button: Stateful<Div>,
    label: String,
    open: bool,
    show: impl Fn(&mut T, bool, &mut Window, &mut Context<T>) + Copy + 'static,
    cx: &mut Context<T>,
) -> Stateful<Div> {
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
                    show(this, false, window, cx);
                }
            }),
        )
        .on_click(
            cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                if event.is_keyboard() {
                    show(this, true, window, cx);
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
    label: &'static str,
    action: A,
    icon: Option<&'static [u8]>,
    separator: bool,
    selector: String,
}

impl<A> MenuItem<A> {
    pub fn new(label: &'static str, action: A) -> Self {
        Self {
            label,
            action,
            icon: None,
            separator: false,
            selector: label.into(),
        }
    }

    pub fn icon(mut self, icon: &'static [u8]) -> Self {
        self.icon = Some(icon);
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
    pub position: Point<Pixels>,
    pub width: f32,
    pub items: Vec<MenuItem<A>>,
    pub highlighted: Option<usize>,
}

pub struct PopupMenu<A> {
    spec: MenuSpec<A>,
    focus: FocusHandle,
    finish: Finish<A>,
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
            "up" | "down" | "home" | "end" => {
                self.spec.highlighted = Some(match (key, self.spec.highlighted) {
                    ("up", Some(0) | None) => count - 1,
                    ("down", None) => 0,
                    ("down", Some(i)) if i == count - 1 => 0,
                    _ => next_highlight(key, self.spec.highlighted.unwrap_or(0), count),
                });
                cx.notify();
            }
            _ => return,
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
        let list = div()
            .id(self.spec.label)
            .role(Role::Menu)
            .aria_label(self.spec.label)
            .flex()
            .flex_col()
            .p(px(4.))
            .w(px(self.spec.width))
            .rounded(px(THEME.radius.menu))
            .shadow_lg()
            .bg(rgb(THEME.chrome.menu))
            .border_1()
            .border_color(rgb(THEME.chrome.menu_border))
            .occlude()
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
                let row = div()
                    .id(item.label)
                    .debug_selector(move || selector)
                    .role(Role::MenuItem)
                    .aria_label(item.label)
                    .flex()
                    .items_center()
                    .h(px(22.))
                    .px(px(8.))
                    .gap(px(8.))
                    .rounded(px(THEME.radius.control))
                    .when(self.spec.highlighted == Some(index), |s| {
                        s.aria_active_descendant().bg(rgb(THEME.colors.selected()))
                    })
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(THEME.colors.hover)))
                    .when_some(item.icon, |s, icon| {
                        s.child(
                            svg()
                                .data(icon)
                                .size(px(13.))
                                .text_color(rgb(THEME.colors.muted)),
                        )
                    })
                    .child(item.label)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        (this.finish)(&Some(action), window, cx);
                    }));
                div()
                    .when(item.separator, |s| {
                        s.child(
                            div()
                                .my(px(3.))
                                .h(px(1.))
                                .bg(rgb(THEME.chrome.menu_separator)),
                        )
                    })
                    .child(row)
            }));
        deferred(
            anchored()
                .position(self.spec.position)
                .snap_to_window_with_margin(px(4.))
                .child(list),
        )
    }
}
