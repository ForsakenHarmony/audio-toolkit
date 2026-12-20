use super::{group, section, Gallery};
use audio_toolkit_ui::{button, field, shortcut_button};
use gpui::{prelude::*, px, Context, Div};

impl Gallery {
    pub(super) fn buttons(&self, cx: &mut Context<Self>) -> Div {
        section("Buttons").child(
            group()
                .child(field(
                    format!("Count · {}", self.count),
                    button("increment", "Add one")
                        .w(px(72.))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.count += 1;
                            cx.notify();
                        })),
                ))
                .child(field(
                    "Disabled",
                    button("disabled", "Apply").disabled(true).w(px(72.)),
                ))
                .child(
                    shortcut_button("reset", "Reset count", "R").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.count = 0;
                            cx.notify();
                        },
                    )),
                ),
        )
    }
}
