use super::{group, hint, section, Gallery};
use audio_toolkit_ui::{dropdown_field, field, menu_trigger, MenuItem, MenuSpec, PopupMenu};
use gpui::{prelude::*, Context, Div, Focusable};

impl Gallery {
    pub(super) fn menus(&self, cx: &mut Context<Self>) -> Div {
        let trigger = menu_trigger(
            dropdown_field("Sort by")
                .id("sort")
                .debug_selector(|| "sort".into())
                .track_focus(&self.menu_focus)
                .when_some(self.menu.clone(), |button, menu| {
                    button.child(
                        gpui::div()
                            .absolute()
                            .left_0()
                            .top_full()
                            .child(gpui::deferred(
                                gpui::anchored()
                                    .snap_to_window_with_margin(gpui::px(4.))
                                    .child(menu),
                            )),
                    )
                }),
            "Sort by".into(),
            self.menu.is_some(),
            move |this, keyboard, window, cx| {
                let spec = MenuSpec {
                    label: "Sort by",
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
