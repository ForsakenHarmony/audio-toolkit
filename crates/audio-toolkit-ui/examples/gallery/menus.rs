use super::{group, hint, section, Gallery};
use audio_toolkit_theme::THEME;
use audio_toolkit_ui::{control_bounds, field, menu_trigger, row, MenuItem, MenuSpec, PopupMenu};
use gpui::{prelude::*, px, rgb, Context, Div, Focusable};

impl Gallery {
    pub(super) fn menus(&self, cx: &mut Context<Self>) -> Div {
        let (bounds, probe) = control_bounds();
        let trigger = menu_trigger(
            row()
                .id("sort")
                .debug_selector(|| "sort".into())
                .track_focus(&self.menu_focus)
                .px(px(8.))
                .rounded(px(THEME.radius.control))
                .bg(rgb(THEME.colors.field))
                .child("Sort by ▾")
                .child(probe),
            "Sort by".into(),
            self.menu.is_some(),
            move |this, keyboard, window, cx| {
                let spec = MenuSpec {
                    label: "Sort by",
                    position: bounds.get().bottom_left(),
                    width: 134.,
                    items: vec![
                        MenuItem::new("Name", "Name"),
                        MenuItem::new("Date added", "Date added"),
                        MenuItem::new("Manual order", "Manual order").separator_before(),
                    ],
                    highlighted: keyboard.then_some(0),
                };
                let finish = cx.listener(|this, choice: &Option<&'static str>, window, cx| {
                    this.menu = None;
                    if let Some(sort) = choice {
                        this.sort = sort;
                    }
                    window.focus(&this.menu_focus, cx);
                    cx.notify();
                });
                let menu = cx.new(|cx| PopupMenu::new(spec, finish, cx));
                window.focus(&menu.focus_handle(cx), cx);
                this.menu = Some(menu);
                cx.notify();
            },
            cx,
        );
        section("Menus")
            .child(
                group()
                    .child(field("Popup menu", trigger))
                    .child(field("Order", self.sort)),
            )
            .child(hint("Up / Down highlight · Enter selects · Esc dismisses"))
    }
}
