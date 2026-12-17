use super::{leader, row, CAPTION, VALUE};
use crate::{
    comparison::signed,
    theme::{ACTIVE, BRIGHT},
    AudioToolkitApp,
};
use gpui::{
    canvas, div, fill, point, prelude::*, px, relative, rgb, size, Bounds, Context, Div, Role,
};

#[derive(Clone, Copy)]
pub(crate) struct Meter {
    db: f32,
    peak: f32,
    hold: f32,
    pub(super) clipped: bool,
}

impl Default for Meter {
    fn default() -> Self {
        Self {
            db: -60.,
            peak: -60.,
            hold: 0.,
            clipped: false,
        }
    }
}

impl Meter {
    pub(super) fn update(&mut self, db: f32, elapsed: f32) {
        self.db = db;
        self.clipped |= db >= 0.;
        self.hold -= elapsed;
        if db >= self.peak || self.hold <= 0. || !db.is_finite() {
            self.peak = db;
            self.hold = 1.5;
        }
    }

    pub(super) fn render(
        self,
        label: String,
        reference: bool,
        cx: &mut Context<AudioToolkitApp>,
    ) -> Div {
        let db = if self.db.is_finite() {
            signed(self.db, 1)
        } else {
            "−∞".into()
        };
        let id = if reference { "ref-clip" } else { "mic-clip" };
        let clip = div()
            .id(id)
            .debug_selector(move || id.to_string())
            .role(Role::Button)
            .aria_label(format!("Clear {label} clip indicator"))
            .focusable()
            .tab_stop(true)
            .cursor_pointer()
            .text_size(px(9.))
            .text_center()
            .line_height(px(13.))
            .w(px(29.))
            .rounded(px(3.))
            .bg(rgb(if self.clipped { 0xbc4043 } else { 0x171719 }))
            .text_color(rgb(if self.clipped { 0xffffff } else { 0x9b9ba0 }))
            .hover(|s| s.text_color(rgb(BRIGHT)))
            .focus_visible(|s| s.text_color(rgb(ACTIVE)))
            .child("CLIP")
            .on_click(cx.listener(move |this, _, _, cx| {
                let meter = if reference {
                    &mut this.transport.reference
                } else {
                    &mut this.transport.mic
                };
                meter.clipped = false;
                cx.notify();
            }));
        div()
            .flex()
            .flex_col()
            .child(
                row()
                    .gap(px(4.))
                    .child(div().text_color(rgb(BRIGHT)).child(label))
                    .child(leader())
                    .child(div().text_color(rgb(VALUE)).child(format!("{db} dBFS")))
                    .child(clip),
            )
            .child(
                div()
                    .h(px(6.))
                    .mb(px(2.))
                    .rounded(px(2.))
                    .overflow_hidden()
                    .bg(rgb(0x141415))
                    .child(
                        canvas(
                            |_, _, _| (),
                            move |bounds, (), window, _| {
                                let width = bounds.size.width;
                                for (low, high, color) in [
                                    (-60., -6., 0xababab),
                                    (-6., -1.5, 0xddaa00),
                                    (-1.5, 0., 0xff3333),
                                ] {
                                    if self.db <= low {
                                        break;
                                    }
                                    let start = width * meter_position(low);
                                    let end = width * meter_position(self.db.min(high));
                                    window.paint_quad(fill(
                                        Bounds::new(
                                            bounds.origin + point(start, px(0.)),
                                            size(end - start, bounds.size.height),
                                        ),
                                        rgb(color),
                                    ));
                                }
                                let peak = (width * meter_position(self.peak)).min(width - px(2.));
                                window.paint_quad(fill(
                                    Bounds::new(
                                        bounds.origin + point(peak, px(0.)),
                                        size(px(2.), bounds.size.height),
                                    ),
                                    rgb(0xf8f8f8),
                                ));
                            },
                        )
                        .size_full(),
                    ),
            )
    }
}

// Reserve half of the meter for the upper 20 dB.
fn meter_position(db: f32) -> f32 {
    let db = db.clamp(-60., 0.);
    if db < -20. {
        (db + 60.) / 80.
    } else {
        1. + db / 40.
    }
}

pub(super) fn scale() -> Div {
    div()
        .relative()
        .h(px(15.))
        .text_color(rgb(CAPTION))
        .text_size(px(9.5))
        .children([-60, -40, -20, -12, -6, 0].map(|db| {
            let position = relative(meter_position(db as f32));
            let offset = match db {
                -60 => 0.,
                0 => -22.,
                _ => -11.,
            };
            div()
                .absolute()
                .left(position)
                .top(px(-2.))
                .child(div().w(px(1.)).h(px(3.)).bg(rgb(0x888888)))
                .child(
                    div()
                        .absolute()
                        .top(px(4.))
                        .left(px(offset))
                        .w(px(22.))
                        .line_height(px(12.))
                        .when(db == 0, |v| v.text_right())
                        .when(db != 0 && db != -60, |v| v.text_center())
                        .child(db.to_string()),
                )
        }))
}
