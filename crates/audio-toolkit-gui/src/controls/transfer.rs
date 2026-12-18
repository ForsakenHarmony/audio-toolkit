use super::{body, button, leader, meter, row, Spacing};
use crate::{comparison::signed, AudioToolkitApp};
use audio_toolkit_ui::theme::THEME;
use audio_toolkit_ui::Dropdown;
use gpui::{div, prelude::*, px, relative, rgb, svg, Context, Div, Window};

const INPUTS: &[&str] = &["Mic 1 · On-axis", "Mic 2 · 30°", "Mic 3 · Front"];
const AVERAGES: [u8; 4] = [1, 4, 8, 16];
const SMOOTHING: [f32; 4] = [1.6, 1., 0.6, 0.25];

impl AudioToolkitApp {
    pub(crate) fn transfer(
        &self,
        tile: crate::layout::TileId,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let spacing = Spacing::for_window(window);
        let heading = |label| {
            row()
                .h(px(spacing.heading))
                .px(px(1.))
                .justify_between()
                .font_weight(THEME.font.bold)
                .child(label)
        };
        let c = &self.comparison;
        let live = c.trace(0);
        let delay = live.delay;
        let offset = live.arrival - delay;
        body()
            .id("transfer-fields")
            .overflow_y_scroll()
            .child(
                spacing
                    .group()
                    .child(self.field(
                        tile,
                        ("input", "Input"),
                        INPUTS,
                        live.input as usize - 1,
                        cx,
                        |this, i, cx| this.edit(cx, |c| c.set_input(i as u8 + 1)),
                    ))
                    .child(div().mt(px(spacing.gap)).child(self.transport.mic.render(
                        format!("Meas · IN {}", live.input),
                        false,
                        cx,
                    )))
                    .child(
                        self.transport
                            .reference
                            .render("Ref · IN 4".into(), true, cx),
                    )
                    .child(meter::scale()),
            )
            .child(
                heading("Reference delay · ms").child(
                    div()
                        .text_size(px(THEME.font.caption))
                        .text_color(rgb(THEME.colors.value))
                        .font_weight(THEME.font.regular)
                        .child(format!(
                            "{:.0} smp · {:.2} m",
                            (delay * 48.).round(),
                            delay * 0.343
                        )),
                ),
            )
            .child(
                spacing.group().pb_0().child(self.delay(tile, cx)).child(
                    row().h(px(21.)).child("Offset").child(leader()).child(
                        div()
                            .text_color(rgb(THEME.colors.value))
                            .child(format!("{} ms", signed(offset, 2))),
                    ),
                ),
            )
            .child(heading("Analysis"))
            .child(
                spacing
                    .group()
                    .gap(px(spacing.gap))
                    .child(
                        self.field(
                            tile,
                            ("avg", "Averaging"),
                            &["1", "4", "8", "16"],
                            AVERAGES
                                .iter()
                                .position(|&n| n == c.display.averages)
                                .unwrap(),
                            cx,
                            |this, i, cx| this.edit(cx, |c| c.display.averages = AVERAGES[i]),
                        ),
                    )
                    .child(
                        self.field(
                            tile,
                            ("smooth", "Smoothing"),
                            &["Off", "1/24 oct", "1/12 oct", "1/3 oct"],
                            SMOOTHING
                                .iter()
                                .position(|&n| n == c.display.smoothing)
                                .unwrap(),
                            cx,
                            |this, i, cx| this.edit(cx, |c| c.display.smoothing = SMOOTHING[i]),
                        ),
                    ),
            )
            .child(
                button("capture", "Capture trace")
                    .aria_keyshortcuts("C")
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(crate::chrome::CaptureTrace), cx)
                    })
                    .mt(px(spacing.gap * 2.))
                    .relative()
                    .h(px(23.))
                    .flex_none()
                    .border_0()
                    .bg(rgb(THEME.controls.capture))
                    .child(
                        div()
                            .absolute()
                            .right(px(6.))
                            .top(px(4.))
                            .px(px(4.))
                            .border_1()
                            .border_color(rgb(THEME.controls.shortcut_border))
                            .rounded(px(THEME.radius.control))
                            .text_size(px(THEME.font.small))
                            .line_height(px(THEME.font.caption_line))
                            .text_color(rgb(THEME.controls.shortcut_text))
                            .child("C"),
                    ),
            )
    }

    fn field(
        &self,
        tile: crate::layout::TileId,
        (id, label): (&'static str, &'static str),
        options: &'static [&'static str],
        current: usize,
        cx: &mut Context<Self>,
        choose: impl Fn(&mut Self, usize, &mut Context<Self>) + Copy + 'static,
    ) -> Div {
        let chevron = svg()
            .size(px(10.))
            .flex_none()
            .text_color(rgb(THEME.colors.bright))
            .data(include_bytes!("../../assets/icons/field-down.svg"));
        let trigger = row()
            .w(relative(if id == "input" { 0.69 } else { 0.47 }))
            .pl(px(9.))
            .pr(px(3.))
            .justify_between()
            .rounded(px(THEME.radius.control))
            .bg(rgb(THEME.controls.field))
            .text_color(rgb(THEME.colors.bright))
            .child(div().min_w_0().truncate().child(options[current]))
            .child(chevron);
        row().child(label).child(leader()).child(self.dropdown(
            tile,
            Dropdown::new(id, label, options, current),
            trigger,
            cx,
            choose,
        ))
    }
}
