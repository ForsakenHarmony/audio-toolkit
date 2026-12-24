use super::form;
use crate::{comparison::signed, AudioToolkitApp};
use audio_toolkit_audio_ui::meter_scale;
use audio_toolkit_theme::{ui, THEME};
use audio_toolkit_tiling::DropdownHost;
use audio_toolkit_ui::{field, scrollable_form, shortcut_button, Dropdown};
use gpui::{div, prelude::*, rgb, Context, Div, Window};

const INPUTS: &[&str] = &["Mic 1 · On-axis", "Mic 2 · 30°", "Mic 3 · Front"];
const AVERAGES: [u8; 4] = [1, 4, 8, 16];
const SMOOTHING: [f32; 4] = [1.6, 1., 0.6, 0.25];

impl AudioToolkitApp {
    pub(crate) fn transfer(
        &self,
        tile: crate::layout::TileId,
        narrow: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let spacing = form(window);
        let c = &self.comparison;
        let live = c.trace(0);
        let delay = live.delay;
        let offset = live.arrival - delay;
        let samples = (delay * 48.).round();
        let (heading, units) = if narrow {
            ("Delay · ms", format!("{samples:.0} smp"))
        } else {
            (
                "Reference delay · ms",
                format!("{samples:.0} smp · {:.2} m", delay * 0.343),
            )
        };
        scrollable_form("transfer-fields")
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
                    .child(div().mt(ui(spacing.gap)).child(self.transport.mic.render(
                        if narrow {
                            format!("In {}", live.input)
                        } else {
                            format!("Meas · IN {}", live.input)
                        },
                        false,
                        cx,
                    )))
                    .child(self.transport.reference.render(
                        if narrow { "Ref 4" } else { "Ref · IN 4" }.into(),
                        true,
                        cx,
                    ))
                    .child(meter_scale()),
            )
            .child(
                spacing.heading(heading).child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(ui(THEME.font.caption))
                        .text_color(rgb(THEME.colors.value))
                        .font_weight(THEME.font.regular)
                        .child(units),
                ),
            )
            .child(
                spacing
                    .group()
                    .pb_0()
                    .child(self.delay(tile, narrow, cx))
                    .child(
                        field(
                            "Offset",
                            div()
                                .text_color(rgb(THEME.colors.value))
                                .child(format!("{} ms", signed(offset, 2))),
                        )
                        .h(ui(21.)),
                    ),
            )
            .child(spacing.heading("Analysis"))
            .child(
                spacing
                    .group()
                    .gap(ui(spacing.gap))
                    .child(
                        self.field(
                            tile,
                            ("avg", if narrow { "Avg" } else { "Averaging" }),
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
                            ("smooth", if narrow { "Smooth" } else { "Smoothing" }),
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
                shortcut_button("capture", crate::chrome::CAPTURE_LIVE, "C")
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(crate::chrome::CaptureLive), cx)
                    })
                    .mt(ui(spacing.gap * 2.)),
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
        let dropdown = Dropdown::new(id, label, options, current);
        let width = if id == "input" { 0.69 } else { 0.47 };
        field(
            label,
            self.dropdown(tile, dropdown, dropdown.field_trigger(width), cx, choose),
        )
    }
}
