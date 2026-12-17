use super::{body, button, leader, meter, row, Spacing, FIELD, VALUE};
use crate::{comparison::signed, theme::BRIGHT, AudioToolkitApp};
use audio_toolkit_ui::Dropdown;
use gpui::{div, prelude::*, px, relative, rgb, svg, Context, Div, FontWeight, Window};

const INPUTS: &[&str] = &["Mic 1 · On-axis", "Mic 2 · 30°", "Mic 3 · Front"];
const AVERAGES: [u8; 4] = [1, 4, 8, 16];
const SMOOTHING: [f32; 4] = [1.6, 1., 0.6, 0.25];

impl AudioToolkitApp {
    pub(crate) fn transfer(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let spacing = Spacing::for_window(window);
        let heading = |label| {
            row()
                .h(px(spacing.heading))
                .px(px(1.))
                .justify_between()
                .font_weight(FontWeight::BOLD)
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
                        "input",
                        "Input",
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
                        .text_size(px(10.5))
                        .text_color(rgb(VALUE))
                        .font_weight(FontWeight::NORMAL)
                        .child(format!(
                            "{:.0} smp · {:.2} m",
                            (delay * 48.).round(),
                            delay * 0.343
                        )),
                ),
            )
            .child(
                spacing.group().pb_0().child(self.delay(cx)).child(
                    row().h(px(21.)).child("Offset").child(leader()).child(
                        div()
                            .text_color(rgb(VALUE))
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
                            "avg",
                            "Averaging",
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
                            "smooth",
                            "Smoothing",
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
                    .on_click(cx.listener(|this, _, _, cx| this.capture_trace(cx)))
                    .mt(px(spacing.gap * 2.))
                    .relative()
                    .h(px(23.))
                    .flex_none()
                    .border_0()
                    .bg(rgb(0x3d3d40))
                    .child(
                        div()
                            .absolute()
                            .right(px(6.))
                            .top(px(4.))
                            .px(px(4.))
                            .border_1()
                            .border_color(rgb(0x626265))
                            .rounded(px(3.))
                            .text_size(px(10.))
                            .line_height(px(13.))
                            .text_color(rgb(0xc4c4c6))
                            .child("C"),
                    ),
            )
    }

    fn field(
        &self,
        id: &'static str,
        label: &'static str,
        options: &'static [&'static str],
        current: usize,
        cx: &mut Context<Self>,
        choose: impl Fn(&mut Self, usize, &mut Context<Self>) + Copy + 'static,
    ) -> Div {
        let chevron = svg()
            .size(px(10.))
            .flex_none()
            .text_color(rgb(BRIGHT))
            .data(include_bytes!("../../assets/icons/field-down.svg"));
        let trigger = row()
            .w(relative(if id == "input" { 0.69 } else { 0.47 }))
            .pl(px(9.))
            .pr(px(3.))
            .justify_between()
            .rounded(px(3.))
            .bg(rgb(FIELD))
            .text_color(rgb(BRIGHT))
            .child(div().min_w_0().truncate().child(options[current]))
            .child(chevron);
        row().child(label).child(leader()).child(self.dropdown(
            Dropdown::new(id, label, options, current),
            trigger,
            cx,
            choose,
        ))
    }
}
