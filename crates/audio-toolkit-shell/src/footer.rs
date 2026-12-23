use audio_toolkit_theme::THEME;
use gpui::{div, prelude::*, px, rgb, Div, SharedString, Stateful};

pub const FOOTER_HEIGHT: f32 = 22.;

pub fn footer(active: &'static str) -> Div {
    div()
        .relative()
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

pub fn footer_divider() -> Div {
    div().w(px(1.)).h(px(13.)).bg(rgb(THEME.colors.border))
}

gpui::actions!(chrome, [UndoLayout, ResetLayout]);

fn footer_button(id: &'static str, label: impl Into<SharedString>, enabled: bool) -> Stateful<Div> {
    div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(label)
        .aria_disabled(!enabled)
        .rounded(px(THEME.radius.control))
        .when(!enabled, |s| s.opacity(THEME.opacity.disabled_button))
        .when(enabled, |s| {
            s.focusable()
                .tab_stop(true)
                .focus_visible(|s| s.bg(rgb(THEME.colors.selected())))
                .cursor_pointer()
        })
}

pub fn layout_buttons(can_undo: bool) -> impl IntoIterator<Item = impl IntoElement> {
    ["Undo", "Reset"].map(|label| {
        let enabled = label == "Reset" || can_undo;
        footer_button(label, format!("{label} layout"), enabled)
            .debug_selector(move || format!("layout-{label}"))
            .px(px(6.))
            .py(px(2.))
            .bg(rgb(THEME.colors.surface))
            .child(label)
            .when(enabled, |s| {
                s.hover(|s| s.bg(rgb(THEME.colors.hover)))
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

/// Center the status on the window, independent of the width of either side.
pub fn centered_status(id: &'static str, label: String) -> Div {
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div().debug_selector(move || id.into()).child(
                status(label.clone())
                    .id(id)
                    .role(gpui::Role::Status)
                    .debug_selector(move || label),
            ),
        )
}

/// A shortcut hint that can also be activated by pointer or keyboard.
pub fn shortcut_action(id: &'static str, key: &'static str, label: &'static str) -> Stateful<Div> {
    footer_button(id, label, true)
        .debug_selector(move || id.into())
        .aria_keyshortcuts(key)
        .hover(|s| s.text_color(rgb(THEME.colors.text)))
        .child(shortcut(key, label))
}

pub fn shortcut(key: &'static str, label: &'static str) -> impl IntoElement {
    div()
        .debug_selector(move || format!("shortcut-{key}"))
        .flex()
        .items_center()
        .gap(px(2.))
        .child(super::keycap(if key == "Escape" { "Esc" } else { key }))
        .child(label)
}
