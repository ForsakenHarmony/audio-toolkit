use crate::{menu_chevron, menu_row, menu_surface, row, Navigation};
use audio_toolkit_theme::{ui, THEME};
use gpui::{
    anchored, canvas, div, point, prelude::*, px, relative, rgb, AccessibleAction, Anchor,
    AvailableSpace, Context, Div, KeyDownEvent, MouseButton, Role, ScrollHandle,
};

/// Shared value and disclosure arrow for form fields and tile headers.
pub fn dropdown_label(value: impl Into<gpui::SharedString>) -> Div {
    row()
        .gap(ui(4.))
        .whitespace_nowrap()
        .rounded(ui(THEME.radius.control))
        .child(div().min_w_0().truncate().child(value.into()))
        .child(menu_chevron(false))
}

/// Filled trigger for a form row. Tile headers use the plain label.
pub fn dropdown_field(value: impl Into<gpui::SharedString>) -> Div {
    dropdown_label(value)
        .pl(ui(9.))
        .pr(ui(3.))
        .justify_between()
        .bg(rgb(THEME.colors.field))
        .text_color(rgb(THEME.colors.bright))
}

/// Transient popup state. Keep one slot per group of mutually exclusive menus.
#[derive(Clone)]
pub struct OpenDropdown {
    id: &'static str,
    highlighted: usize,
    scroll: ScrollHandle,
}

impl OpenDropdown {
    pub fn id(&self) -> &'static str {
        self.id
    }
}

/// A controlled list of choices. The caller supplies the visible trigger and
/// receives a selection only when the user confirms an option.
#[derive(Clone, Copy)]
pub struct Dropdown<'a> {
    id: &'static str,
    label: &'static str,
    options: &'a [&'a str],
    selected: usize,
    parent_popup: Option<usize>,
}

impl<'a> Dropdown<'a> {
    /// The selected index must refer to an existing option.
    pub fn new(
        id: &'static str,
        label: &'static str,
        options: &'a [&'a str],
        selected: usize,
    ) -> Self {
        assert!(selected < options.len(), "invalid selection for {id}");
        Self {
            id,
            label,
            options,
            selected,
            parent_popup: None,
        }
    }

    /// Draw above the enclosing popup and let it manage Tab traversal.
    pub fn in_popup(mut self, priority: usize) -> Self {
        self.parent_popup = Some(priority);
        self
    }

    pub fn value(self) -> &'a str {
        self.options[self.selected]
    }

    /// A standard field trigger with a fractional width in its row.
    pub fn field_trigger(self, width: f32) -> Div {
        dropdown_field(self.value().to_owned())
            .min_w_0()
            .flex_shrink(1.)
            .w(relative(width))
    }

    pub fn render<T: 'static>(
        self,
        trigger: Div,
        active: Option<&OpenDropdown>,
        cx: &Context<T>,
        set_active: impl Fn(&mut T, Option<OpenDropdown>) + Copy + 'static,
        choose: impl Fn(&mut T, usize, &mut Context<T>) + Copy + 'static,
    ) -> impl IntoElement {
        let id = self.id;
        let count = self.options.len();
        let open = active.filter(|menu| menu.id == id);
        let expanded = open.is_some();
        let keyboard = open.cloned();
        let nested = self.parent_popup.is_some();
        let popup = move || {
            let scroll = ScrollHandle::new();
            scroll.scroll_to_item(self.selected);
            OpenDropdown {
                id,
                highlighted: self.selected,
                scroll,
            }
        };
        let trigger = trigger
            .id(id)
            .debug_selector(move || id.to_string())
            .role(Role::ComboBox)
            .aria_label(self.label)
            .aria_value(self.value().to_owned())
            .aria_expanded(expanded)
            .focusable()
            .tab_stop(true)
            .focus_visible(|s| {
                s.bg(rgb(THEME.colors.selected()))
                    .text_color(rgb(THEME.colors.accent))
            })
            .cursor_pointer()
            .hover(|s| s.bg(rgb(THEME.colors.hover)))
            .when(expanded, |s| s.bg(rgb(THEME.colors.selected())))
            .on_mouse_down(MouseButton::Left, |event, _, cx| {
                // Keep double-clicks inside the control when its parent is also clickable.
                if event.click_count > 1 {
                    cx.stop_propagation();
                }
            })
            .on_a11y_action(AccessibleAction::Expand, {
                let show = cx.listener(move |this, _: &(), _, cx| {
                    set_active(this, Some(popup()));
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
                set_active(this, (!expanded).then(popup));
                cx.notify();
            }))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                let key = event.keystroke.key.as_str();
                if key == "tab" && expanded {
                    set_active(this, None);
                    if !nested {
                        crate::tab_focus(event.keystroke.modifiers.shift, window, cx);
                        cx.stop_propagation();
                    }
                    cx.notify();
                    return;
                }
                match (keyboard.clone(), key) {
                    (None, "up" | "down" | "enter" | "space") => set_active(this, Some(popup())),
                    (None, _) => return,
                    (Some(_), "escape") => set_active(this, None),
                    (Some(menu), "enter" | "space") => {
                        set_active(this, None);
                        choose(this, menu.highlighted, cx);
                    }
                    (Some(mut menu), _) => {
                        // Consume other keys while open to keep workspace shortcuts out.
                        if let Some(index) =
                            Navigation::Dropdown.next_highlight(key, Some(menu.highlighted), count)
                        {
                            menu.highlighted = index;
                            menu.scroll.scroll_to_item(index);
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
        menu: &OpenDropdown,
        cx: &Context<T>,
        set_active: impl Fn(&mut T, Option<OpenDropdown>) + Copy + 'static,
        choose: impl Fn(&mut T, usize, &mut Context<T>) + Copy + 'static,
    ) -> impl IntoElement {
        let Self {
            id,
            label,
            options: labels,
            selected,
            parent_popup,
        } = self;
        let list = menu_surface()
            .id(format!("{id}-options"))
            .debug_selector(move || format!("{id}-options"))
            .role(Role::ListBox)
            .max_h(ui(228.))
            .max_w(ui(460.))
            .overflow_y_scroll()
            .track_scroll(&menu.scroll)
            .aria_label(label)
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .children(labels.iter().enumerate().map(|(index, &label)| {
                menu_row()
                    .id((id, index))
                    .debug_selector(move || format!("{id}-option-{index}"))
                    .role(Role::ListBoxOption)
                    .flex_none()
                    .aria_label(label.to_owned())
                    .aria_position_in_set(index + 1)
                    .aria_size_of_set(labels.len())
                    .aria_selected(index == selected)
                    .when(index == menu.highlighted, |s| {
                        s.aria_active_descendant()
                            .bg(rgb(THEME.colors.selected()))
                            .text_color(rgb(THEME.colors.bright))
                    })
                    .hover(|s| s.bg(rgb(THEME.colors.hover)))
                    .cursor_pointer()
                    .child(
                        div()
                            .w(ui(10.))
                            .text_color(rgb(THEME.colors.accent))
                            .when(index == selected, |s| s.child("✓")),
                    )
                    .child(div().truncate().child(label.to_owned()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        set_active(this, None);
                        choose(this, index, cx);
                        cx.notify();
                        cx.stop_propagation();
                    }))
            }));
        let dismiss = cx.listener(move |this, _: &(), _, cx| {
            set_active(this, None);
            cx.notify();
        });

        // A display move can snap the trigger to different edges while the list
        // is open. Anchor and hit-test against the same frame's trigger bounds.
        canvas(
            move |bounds, window, cx| {
                let list =
                    list.min_w(bounds.size.width)
                        .on_mouse_down_out(move |event, window, cx| {
                            if !bounds.contains(&event.position) {
                                dismiss(&(), window, cx);
                            }
                        });
                let mut popup = anchored()
                    .anchor(Anchor::TopRight)
                    .attach(bounds, Anchor::BottomRight)
                    .offset(point(px(0.), px(2.)))
                    .snap_to_window_with_margin(px(3.))
                    .child(list)
                    .into_any_element();
                popup.layout_as_root(
                    gpui::size(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
                    window,
                    cx,
                );
                window.defer_draw(
                    popup,
                    Default::default(),
                    parent_popup.unwrap_or_default(),
                    None,
                );
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }
}
