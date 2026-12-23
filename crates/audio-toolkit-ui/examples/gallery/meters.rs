use super::{hint, section, Gallery};
use audio_toolkit_audio_ui::LevelMeters;
use audio_toolkit_ui::{button, row};
use audio_toolkit_units::SamplePeak;
use gpui::{div, prelude::*, px, Context, Div, Entity, Window};

pub(super) struct Example {
    view: Entity<LevelMeters>,
    hits: usize,
}

impl Example {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Gallery>) -> Self {
        let view = cx.new(|cx| LevelMeters::new(&[0, 1], window, cx));
        let mut example = Self { view, hits: 0 };
        example.new_sweep(cx);
        example
    }

    fn new_sweep(&mut self, cx: &mut Context<Gallery>) {
        self.hits = 0;
        self.view.update(cx, |meters, cx| meters.reset(cx));
        self.show([0.03162278, -0.24, 0.55], cx);
    }

    fn hit(&mut self, cx: &mut Context<Gallery>) {
        self.hits += 1;
        // A 16-bit maximum and a 32-bit sample one step below maximum
        // display the same rounded level. Only the first reached full scale.
        self.show([0.03162278, 32767. / 32768., 1.], cx);
    }

    fn show(&self, [out, first, second]: [f32; 3], cx: &mut Context<Gallery>) {
        self.view.update(cx, |meters, cx| {
            meters.set_playback(SamplePeak::measure(&[out]), cx);
            meters.set_input(0, SamplePeak::measure(&[first]), self.hits, cx);
            meters.set_input(1, SamplePeak::measure(&[second]), 0, cx);
        });
    }
}

impl Gallery {
    pub(super) fn levels(&self, cx: &mut Context<Self>) -> Div {
        let hit = button("meter-hit", "Hit In 1")
            .flex_1()
            .on_click(cx.listener(|this, _, _, cx| this.meters.hit(cx)));
        let quiet = button("meter-quiet", "Silence")
            .flex_1()
            .on_click(cx.listener(|this, _, _, cx| this.meters.show([0.; 3], cx)));
        let reset = button("meter-reset", "New sweep")
            .flex_1()
            .on_click(cx.listener(|this, _, _, cx| this.meters.new_sweep(cx)));
        div()
            .flex()
            .gap(px(28.))
            .child(div().flex_1().min_w_0().child(self.meters.view.clone()))
            .child(
                section("Meter controls")
                    .child(row().child(hit).child(quiet).child(reset))
                    .child(hint("Click the red light to clear Clip")),
            )
            .child(div().flex_1().min_w_0())
    }
}
