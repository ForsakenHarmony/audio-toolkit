use gpui::{div, prelude::*, px, rgb, App, IntoElement, RenderOnce, Window};

use super::menus::show_hints;
use crate::theme::{BASE, FOOTER_HEIGHT, INK, LINE};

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
            .bg(rgb(BASE))
            .text_size(px(10.5))
            .line_height(px(13.))
            .text_color(rgb(0xa6a6a9))
            .whitespace_nowrap()
            .overflow_hidden()
            .child(
                div()
                    .min_w(px(76.))
                    .text_color(rgb(0xdadadc))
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
            .child(div().w(px(1.)).h(px(13.)).bg(rgb(LINE)))
            .child(div().min_w(px(46.)).text_color(rgb(INK)).child(self.status))
    }
}

fn shortcut(key: &'static str, label: &'static str) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(2.))
        .child(
            div()
                .text_size(px(10.))
                .line_height(px(12.))
                .text_color(rgb(0xd9d9da))
                .border_1()
                .border_color(rgb(0x57575a))
                .rounded(px(3.))
                .px(px(3.))
                .child(key),
        )
        .child(label)
}
