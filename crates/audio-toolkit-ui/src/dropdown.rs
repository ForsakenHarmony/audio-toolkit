use crate::{control_bounds, row, Navigation};
use audio_toolkit_theme::THEME;
use gpui::{
    anchored, deferred, div, point, prelude::*, px, relative, rgb, svg, AccessibleAction, Anchor,
    Bounds, Context, Div, KeyDownEvent, MouseButton, Pixels, Role,
};

/// Transient popup state. Keep one slot per group of mutually exclusive menus.
#[derive(Clone, Copy)]
pub struct OpenDropdown {
    id: &'static str,
    highlighted: usize,
    bounds: Bounds<Pixels>,
}

/// A controlled list of choices. The caller supplies the visible trigger and
/// receives a selection only when the user confirms an option.
#[derive(Clone, Copy)]
pub struct Dropdown {
    id: &'static str,
    label: &'static str,
    options: &'static [&'static str],
    selected: usize,
}

impl Dropdown {
    /// The selected index must refer to an existing option.
    pub fn new(
        id: &'static str,
        label: &'static str,
        options: &'static [&'static str],
        selected: usize,
    ) -> Self {
        assert!(selected < options.len(), "invalid selection for {id}");
        Self {
            id,
            label,
            options,
            selected,
        }
    }

    pub fn value(self) -> &'static str {
        self.options[self.selected]
    }

    /// A standard field trigger with a fractional width in its row.
    pub fn field_trigger(self, width: f32) -> Div {
        let chevron = svg()
            .size(px(10.))
            .flex_none()
            .text_color(rgb(THEME.colors.bright))
            .data(include_bytes!("../assets/field-down.svg"));
        row()
            .w(relative(width))
            .pl(px(9.))
            .pr(px(3.))
            .justify_between()
            .rounded(px(THEME.radius.control))
            .bg(rgb(THEME.colors.field))
            .text_color(rgb(THEME.colors.bright))
            .child(div().min_w_0().truncate().child(self.value()))
            .child(chevron)
    }

    pub fn render<T: 'static>(
        self,
        trigger: Div,
        active: Option<OpenDropdown>,
        cx: &mut Context<T>,
        set_active: impl Fn(&mut T, Option<OpenDropdown>) + Copy + 'static,
        choose: impl Fn(&mut T, usize, &mut Context<T>) + Copy + 'static,
    ) -> impl IntoElement {
        let id = self.id;
        let open = active.filter(|menu| menu.id == id);
        let (bounds, probe) = control_bounds();
        let click = bounds.clone();
        let expand = bounds.clone();
        let popup = move |bounds| OpenDropdown {
            id,
            highlighted: self.selected,
            bounds,
        };
        let trigger = trigger
            .id(id)
            .debug_selector(move || id.to_string())
            .role(Role::ComboBox)
            .aria_label(self.label)
            .aria_value(self.value())
            .aria_expanded(open.is_some())
            .focusable()
            .tab_stop(true)
            .focus_visible(|s| {
                s.bg(rgb(THEME.colors.selected()))
                    .text_color(rgb(THEME.colors.accent))
            })
            .cursor_pointer()
            .hover(|s| s.bg(rgb(THEME.colors.hover)))
            .when(open.is_some(), |s| s.bg(rgb(THEME.colors.selected())))
            .child(probe)
            .on_mouse_down(MouseButton::Left, |event, _, cx| {
                // Keep double-clicks inside the control when its parent is also clickable.
                if event.click_count > 1 {
                    cx.stop_propagation();
                }
            })
            .on_a11y_action(AccessibleAction::Expand, {
                let show = cx.listener(move |this, _: &(), _, cx| {
                    set_active(this, Some(popup(expand.get())));
                    cx.notify();
                });
                move |_, window, cx| show(&(), window, cx)
            })
            .on_a11y_action(AccessibleAction::Collapse, {
                let hide = cx.listener(move |this, _: &(), _, cx| {
                    set_active(this, None);
                    cx.notify();
                });
                move |_, window, cx| hide(&(), window, cx)
            })
            .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, cx| {
                // Enter and Space are handled on keydown. GPUI synthesizes
                // another click on keyup when the trigger still has focus.
                if event.is_keyboard() {
                    return;
                }
                set_active(this, open.is_none().then(|| popup(click.get())));
                cx.notify();
            }))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                let key = event.keystroke.key.as_str();
                if key == "tab" && open.is_some() {
                    set_active(this, None);
                    if event.keystroke.modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                    cx.stop_propagation();
                    cx.notify();
                    return;
                }
                match (open, key) {
                    (None, "up" | "down" | "enter" | "space") => {
                        set_active(this, Some(popup(bounds.get())))
                    }
                    (None, _) => return,
                    (Some(_), "escape") => set_active(this, None),
                    (Some(menu), "enter" | "space") => {
                        set_active(this, None);
                        choose(this, menu.highlighted, cx);
                    }
                    (Some(mut menu), _) => {
                        // Consume other keys while open to keep workspace shortcuts out.
                        if let Some(index) = Navigation::Dropdown.next_highlight(
                            key,
                            Some(menu.highlighted),
                            self.options.len(),
                        ) {
                            menu.highlighted = index;
                            set_active(this, Some(menu));
                        }
                    }
                }
                window.prevent_default();
                cx.stop_propagation();
                cx.notify();
            }));
        let Some(menu) = open else { return trigger };
        trigger.child(self.popup(menu, cx, set_active, choose))
    }

    fn popup<T: 'static>(
        self,
        menu: OpenDropdown,
        cx: &mut Context<T>,
        set_active: impl Fn(&mut T, Option<OpenDropdown>) + Copy + 'static,
        choose: impl Fn(&mut T, usize, &mut Context<T>) + Copy + 'static,
    ) -> impl IntoElement {
        let Self {
            id,
            label,
            options: labels,
            selected,
        } = self;
        let list = div()
            .id(format!("{id}-options"))
            .role(Role::ListBox)
            .aria_label(label)
            .occlude()
            .flex()
            .flex_col()
            .p(px(3.))
            .min_w(menu.bounds.size.width.max(px(98.)))
            .rounded(px(THEME.radius.menu))
            .bg(rgb(THEME.colors.surface))
            .text_color(rgb(THEME.colors.text))
            .border_1()
            .border_color(rgb(THEME.colors.hover))
            .shadow_lg()
            .on_mouse_down_out(
                cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                    if menu.bounds.contains(&event.position) {
                        return;
                    }
                    set_active(this, None);
                    cx.notify();
                }),
            )
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .children(labels.iter().enumerate().map(|(index, &label)| {
                div()
                    .id((id, index))
                    .debug_selector(move || format!("{id}-option-{index}"))
                    .role(Role::ListBoxOption)
                    .aria_label(label)
                    .aria_position_in_set(index + 1)
                    .aria_size_of_set(labels.len())
                    .aria_selected(index == selected)
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .px(px(6.))
                    .h(px(22.))
                    .rounded(px(THEME.radius.control))
                    .when(index == menu.highlighted, |s| {
                        s.aria_active_descendant()
                            .bg(rgb(THEME.colors.selected()))
                            .text_color(rgb(THEME.colors.bright))
                    })
                    .hover(|s| s.bg(rgb(THEME.colors.hover)))
                    .cursor_pointer()
                    .child(
                        div()
                            .w(px(10.))
                            .text_color(rgb(THEME.colors.accent))
                            .when(index == selected, |s| s.child("✓")),
                    )
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        set_active(this, None);
                        choose(this, index, cx);
                        cx.notify();
                        cx.stop_propagation();
                    }))
            }));
        deferred(
            anchored()
                .attach(menu.bounds, Anchor::BottomLeft)
                .offset(point(px(0.), px(2.)))
                .snap_to_window_with_margin(px(3.))
                .child(list),
        )
    }
}
