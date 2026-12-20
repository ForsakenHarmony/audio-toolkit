use super::{group, hint, section, Gallery};
use audio_toolkit_theme::THEME;
use audio_toolkit_ui::{caption_row, row, Navigation};
use gpui::{div, prelude::*, px, rgb, Context, Div, KeyDownEvent, Role};

const TABS: [&str; 3] = ["Overview", "Details", "History"];

impl Gallery {
    pub(super) fn navigation(&self, cx: &mut Context<Self>) -> Div {
        let tabs = row()
            .id("tabs")
            .role(Role::TabList)
            .aria_label("Views")
            .focusable()
            .tab_stop(true)
            .h(px(24.))
            .gap(px(2.))
            .rounded(px(THEME.radius.control))
            .focus_visible(|s| s.bg(rgb(THEME.colors.focus())))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let key = event.keystroke.key.as_str();
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let next = match key {
                    "1" => Some(0),
                    "2" => Some(1),
                    "3" => Some(2),
                    _ => Navigation::Tabs.next_highlight(key, Some(this.tab), TABS.len()),
                };
                if let Some(index) = next {
                    this.tab = index;
                    window.prevent_default();
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .children(TABS.iter().enumerate().map(|(index, &label)| {
                let selected = self.tab == index;
                div()
                    .id(("tab", index))
                    .role(Role::Tab)
                    .debug_selector(move || format!("tab-{index}"))
                    .aria_label(label)
                    .aria_selected(selected)
                    .flex_1()
                    .text_center()
                    .py(px(3.))
                    .cursor_pointer()
                    .rounded(px(THEME.radius.control))
                    .when(selected, |s| {
                        s.aria_active_descendant()
                            .bg(rgb(THEME.colors.selected()))
                            .text_color(rgb(THEME.colors.selected_text()))
                    })
                    .when(!selected, |s| s.hover(|s| s.bg(rgb(THEME.colors.hover))))
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.tab = index;
                        cx.notify();
                    }))
            }));
        section("Navigation")
            .child(
                group()
                    .child(tabs)
                    .child(caption_row().child("Selected view").child(TABS[self.tab])),
            )
            .child(hint("Focus the tabs · Left / Right, Home / End or 1 to 3"))
    }
}
