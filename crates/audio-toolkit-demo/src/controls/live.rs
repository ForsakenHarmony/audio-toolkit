use super::{
    button, form,
    transport::{MAX_LEVEL, MIN_LEVEL},
    Drag,
};
use crate::AudioToolkitApp;
use audio_toolkit_theme::ui;
use audio_toolkit_ui::{caption_row, field, scrollable_form, slider_field, Linear, Slider};
use gpui::{prelude::*, Context, Window};

impl AudioToolkitApp {
    pub(crate) fn live(
        &self,
        narrow: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let spacing = form(window);
        let t = &self.transport;
        let on = t.generated;
        let toggle = cx.listener(|this, _, _, cx| {
            this.transport.toggle_generator();
            cx.notify();
        });
        let noise = audio_toolkit_ui::switch("noise", "Pink noise · OUT 1", on)
            .on_change(move |_, event, window, cx| toggle(event, window, cx));
        let level = format!("{} dBFS", t.level);
        let slider = self.level_slider(cx);
        scrollable_form("live-fields").child(
            spacing
                .group()
                .gap(ui(spacing.gap))
                .child(
                    field(
                        "All views",
                        button("pause", if t.paused { "Resume" } else { "Pause" })
                            .disabled(!on)
                            .aria_keyshortcuts("Space")
                            .w(ui(61.))
                            .on_click(|_, window, cx| {
                                window.dispatch_action(Box::new(crate::chrome::TogglePause), cx)
                            }),
                    )
                    .when(narrow, |field| field.gap(ui(3.))),
                )
                .child(if narrow {
                    field("Pink noise", noise.w(ui(49.))).gap(ui(3.))
                } else {
                    field("Pink noise · OUT 1", noise)
                })
                .child(slider_field("Level", slider, level).when(narrow, |field| field.gap(ui(3.))))
                .child(
                    caption_row()
                        .child(if t.fade < 1. {
                            format!("Fade in · {:.0}%", t.fade * 100.)
                        } else {
                            "Fade in · 1 s".into()
                        })
                        .child(if narrow { "Max −6" } else { "Max −6 dBFS" }),
                ),
        )
    }

    pub(super) fn set_output_level(&mut self, value: f32) {
        self.transport.set_level(value as i32);
    }

    fn level_slider(&self, cx: &mut Context<Self>) -> impl IntoElement {
        Slider::new(
            "output",
            "Generator level · dBFS",
            self.transport.level as f32,
            Linear::new(MIN_LEVEL as f32, MAX_LEVEL as f32),
            1.,
        )
        .render(
            cx,
            |this, drag| this.drag = Some(Drag::Level(drag)),
            Self::set_output_level,
        )
    }
}
