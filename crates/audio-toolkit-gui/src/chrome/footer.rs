use audio_toolkit_ui::theme::THEME;
use gpui::{div, prelude::*, px, rgb, App, IntoElement, RenderOnce, Window};

use super::menus::show_hints;
use crate::metrics::FOOTER_HEIGHT;

pub(crate) fn footer(active: &'static str, pinned: bool, status: &'static str) -> impl IntoElement {
    Footer {
        active,
        pinned,
        status,
    }
}

#[derive(IntoElement)]
struct Footer {
    active: &'static str,
    pinned: bool,
    status: &'static str,
}

impl RenderOnce for Footer {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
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
                    .child(self.active),
            )
            .when(show_hints(cx), |row| {
                row.children(
                    [
                        ("Drag", "Swap panes"),
                        ("Click", "Pin cursor"),
                        ("Space", "Pause / resume"),
                        ("Esc", "Restore"),
                        ("Shift-click", "Set B"),
                    ]
                    .map(|(key, label)| shortcut(key, label)),
                )
            })
            .child(div().flex_1().min_w_0().truncate().child(if self.pinned {
                "Cursor pinned · Click a plot to release"
            } else {
                "Move across plots to inspect"
            }))
            .child("Simulated audio")
            .child(div().w(px(1.)).h(px(13.)).bg(rgb(THEME.colors.border)))
            .child(
                div()
                    .min_w(px(46.))
                    .text_color(rgb(THEME.colors.text))
                    .child(self.status),
            )
    }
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
