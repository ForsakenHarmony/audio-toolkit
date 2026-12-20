use super::{column, group, section};
use audio_toolkit_theme::THEME;
use audio_toolkit_ui::{caption_row, row};
use gpui::{div, prelude::*, px, rgb, Div};

pub(super) fn typography() -> Div {
    let font = &THEME.font;
    section("Typography")
        .child(
            group().children(
                [
                    ("Title", font.title, font.bold),
                    ("Body", font.body, font.regular),
                    ("Caption", font.caption, font.regular),
                    ("Small", font.small, font.regular),
                ]
                .map(|(label, size, weight)| {
                    caption_row()
                        .child(div().w(px(52.)).child(label))
                        .child(
                            div()
                                .flex_1()
                                .text_color(rgb(THEME.colors.text))
                                .text_size(px(size))
                                .font_weight(weight)
                                .child("Amplitude 0123456789"),
                        )
                        .child(format!("{size} px"))
                }),
            ),
        )
        .child(caption_row().child(font.family).child("Regular / Bold"))
}

pub(super) fn colors() -> Div {
    let c = &THEME.colors;
    let swatches = [
        [("Base", c.base), ("Panel", c.panel), ("Surface", c.surface)],
        [("Border", c.border), ("Field", c.field), ("Hover", c.hover)],
        [("Muted", c.muted), ("Text", c.text), ("Bright", c.bright)],
        [
            ("Selected", c.selected()),
            ("Accent", c.accent),
            ("Signal", c.signal),
        ],
    ];
    section("Colors").child(column(7.).children(swatches.map(|line| {
        div()
            .flex()
            .gap(px(10.))
            .children(line.map(|(label, value)| {
                column(2.)
                    .flex_1()
                    .child(
                        div()
                            .h(px(16.))
                            .rounded(px(THEME.radius.control))
                            .border_1()
                            .border_color(rgb(c.border))
                            .bg(rgb(value)),
                    )
                    .child(
                        row()
                            .justify_between()
                            .text_size(px(THEME.font.small))
                            .child(label)
                            .child(
                                div()
                                    .text_color(rgb(c.muted))
                                    .child(format!("#{value:06X}")),
                            ),
                    )
            }))
    })))
}
