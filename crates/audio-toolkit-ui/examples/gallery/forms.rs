use super::{column, section, Gallery};
use audio_toolkit_ui::{field, switch, Dropdown, Form};
use gpui::{prelude::*, px, Context, Div};

impl Gallery {
    pub(super) fn forms(&self, cx: &mut Context<Self>) -> Div {
        section("Forms").children([false, true].map(|compact| {
            let (title, source, labels) = if compact {
                ("Compact", "compact-source", "compact-labels")
            } else {
                ("Standard", "standard-source", "standard-labels")
            };
            let form = Form::new(compact);
            let choice = Dropdown::new(
                source,
                "Source",
                &["Reference with a deliberately long name", "Left", "Right"],
                self.source,
            );
            let dropdown = choice.render(
                choice.field_trigger(0.55),
                self.dropdown.as_ref(),
                cx,
                |this, menu| this.dropdown = menu,
                |this, index, _| this.source = index,
            );
            let toggle = cx.listener(|this, _, _, cx| {
                this.labels = !this.labels;
                cx.notify();
            });
            column(0.).child(form.heading(title)).child(
                form.group()
                    .gap(px(form.gap))
                    .child(field("Source", dropdown))
                    .child(field(
                        "Show labels",
                        switch(labels, "Show labels", self.labels)
                            .on_change(move |_, event, window, cx| toggle(event, window, cx)),
                    )),
            )
        }))
    }
}
