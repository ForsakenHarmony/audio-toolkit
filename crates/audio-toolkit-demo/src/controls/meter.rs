use super::{leader, row};
use crate::{comparison::signed, AudioToolkitApp};
use audio_toolkit_audio_ui::{clip_light, level_bar};
use audio_toolkit_theme::{ui, THEME};
use gpui::{div, prelude::*, rgb, Context, Div};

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
        let clip = clip_light(id, &label, self.clipped)
            .debug_selector(move || id.to_string())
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
                    .gap(ui(4.))
                    .child(div().text_color(rgb(THEME.colors.bright)).child(label))
                    .child(leader())
                    .child(
                        div()
                            .text_color(rgb(THEME.colors.value))
                            .child(format!("{db} dBFS")),
                    )
                    .child(clip),
            )
            .child(level_bar(self.db, Some(self.peak)).h(ui(6.)).py_0())
    }
}
