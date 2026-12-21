use audio_toolkit_theme::THEME;
use gpui::{div, prelude::*, px, rgb, Div};
pub const FOOTER_HEIGHT: f32 = 22.;
pub fn footer(active: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .flex_none()
        .w_full()
        .h(px(FOOTER_HEIGHT))
        .px(px(5.))
        .gap(px(10.))
        .bg(rgb(THEME.colors.base))
        .text_size(px(THEME.font.caption))
        .line_height(px(THEME.font.caption_line))
        .text_color(rgb(THEME.colors.muted))
        .whitespace_nowrap()
        .overflow_hidden()
        .child(
            div()
                .min_w(px(76.))
                .text_color(rgb(THEME.colors.text))
                .child(active),
        )
}

gpui::actions!(chrome, [UndoLayout, ResetLayout]);

pub fn layout_buttons(can_undo: bool) -> impl IntoIterator<Item = impl IntoElement> {
    ["Undo", "Reset"].map(|label| {
        let enabled = label == "Reset" || can_undo;
        div()
            .id(label)
            .role(gpui::Role::Button)
            .aria_label(format!("{label} layout"))
            .aria_disabled(!enabled)
            .debug_selector(move || format!("layout-{label}"))
            .px(px(6.))
            .py(px(2.))
            .rounded(px(THEME.radius.control))
            .bg(rgb(THEME.colors.surface))
            .child(label)
            .when(!enabled, |s| s.opacity(THEME.opacity.disabled_button))
            .when(enabled, |s| {
                s.focusable()
                    .tab_stop(true)
                    .focus_visible(|s| s.bg(rgb(THEME.colors.selected())))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(THEME.colors.hover)))
                    .on_click(move |_, window, cx| {
                        if label == "Undo" {
                            window.dispatch_action(Box::new(UndoLayout), cx);
                        } else {
                            window.dispatch_action(Box::new(ResetLayout), cx);
                        }
                    })
            })
    })
}

pub fn status(label: impl IntoElement) -> Div {
    div()
        .min_w(px(46.))
        .text_color(rgb(THEME.colors.text))
        .child(label)
}

pub fn shortcut(key: &'static str, label: &'static str) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(2.))
        .child(super::keycap(key))
        .child(label)
}
