use audio_toolkit_ui::theme::THEME;
use gpui::{div, prelude::*, px, rgb, Context, IntoElement};

use super::menus::show_hints;
use crate::{metrics::FOOTER_HEIGHT, AudioToolkitApp};

pub(crate) fn footer(
    active: &'static str,
    can_undo: bool,
    maximized: bool,
    pinned: bool,
    status: &'static str,
    cx: &mut Context<AudioToolkitApp>,
) -> impl IntoElement {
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
        .text_color(rgb(THEME.chrome.footer_text))
        .whitespace_nowrap()
        .overflow_hidden()
        .child(
            div()
                .min_w(px(76.))
                .text_color(rgb(THEME.chrome.footer_active))
                .child(active),
        )
        .when(show_hints(cx) && maximized, |row| {
            row.child(shortcut("Esc", "Restore tile"))
        })
        .when(show_hints(cx) && !maximized, |row| {
            row.children(
                [
                    ("Drag", "Dock tile"),
                    ("Alt-drag", "Copy tile"),
                    ("Space", "Pause / resume"),
                    ("Click", "Pin cursor"),
                    ("Shift-click", "Set B"),
                ]
                .map(|(key, label)| shortcut(key, label)),
            )
        })
        .child(div().flex_1().min_w_0().truncate().child(if pinned {
            "Cursor pinned · Click a plot to release"
        } else {
            "Move across plots to inspect"
        }))
        .children(["Undo", "Reset"].map(|label| {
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
                                window.dispatch_action(Box::new(super::UndoLayout), cx);
                            } else {
                                window.dispatch_action(Box::new(super::ResetLayout), cx);
                            }
                        })
                })
        }))
        .child("Simulated audio")
        .child(div().w(px(1.)).h(px(13.)).bg(rgb(THEME.colors.border)))
        .child(
            div()
                .min_w(px(46.))
                .text_color(rgb(THEME.colors.text))
                .child(status),
        )
}

fn shortcut(key: &'static str, label: &'static str) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(2.))
        .child(
            div()
                .text_size(px(THEME.font.small))
                .line_height(px(THEME.font.small_line))
                .text_color(rgb(THEME.chrome.key_text))
                .border_1()
                .border_color(rgb(THEME.chrome.key_border))
                .rounded(px(THEME.radius.control))
                .px(px(3.))
                .child(key),
        )
        .child(label)
}
