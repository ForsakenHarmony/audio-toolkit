use crate::AudioToolkitApp;
use audio_toolkit_ui::{Linear, SliderDrag};
use gpui::{
    prelude::*, px, Context, Div, MouseButton, MouseMoveEvent, MouseUpEvent, Pixels, Window,
};

#[derive(Clone)]
pub(crate) enum Drag {
    Level(SliderDrag<Linear>),
    Delay {
        start: Pixels,
        original: f32,
        step: i32,
        moved: bool,
    },
}

impl AudioToolkitApp {
    // Listen across the workspace so leaving the field won't strand a drag.
    pub(crate) fn track_drag(&self, root: Div, drag: Drag, cx: &mut Context<Self>) -> Div {
        let (start, original, step, moved) = match drag {
            Drag::Level(slider) => {
                return slider.track(root, cx, Self::set_output_level, |this| this.drag = None)
            }
            Drag::Delay {
                start,
                original,
                step,
                moved,
            } => (start, original, step, moved),
        };
        root.on_mouse_move(
            cx.listener(move |this, event: &MouseMoveEvent, window, cx| {
                if !event.dragging() {
                    this.drag = None;
                    cx.notify();
                    return;
                }
                let dx = (event.position.x - start) / audio_toolkit_theme::interface_scale(window);
                if !moved && dx.abs() < px(3.) {
                    return;
                }
                this.drag = Some(Drag::Delay {
                    start,
                    original,
                    step,
                    moved: true,
                });
                this.edit(cx, |c| c.set_delay(original + f32::from(dx).round() / 100.));
            }),
        )
        .on_mouse_up(MouseButton::Left, cx.listener(Self::finish_drag))
        .on_mouse_up_out(MouseButton::Left, cx.listener(Self::finish_drag))
    }

    fn finish_drag(&mut self, _: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Drag::Delay {
            step, moved: false, ..
        }) = self.drag.take()
        {
            if step == 0 {
                self.begin_delay(window, cx);
            } else {
                self.step_delay(step, cx);
            }
        }
        cx.notify();
    }

    pub(crate) fn cancel_drag(&mut self, cx: &mut Context<Self>) -> bool {
        match self.drag.take() {
            Some(Drag::Level(slider)) => self.set_output_level(slider.original()),
            Some(Drag::Delay { original, .. }) => self.edit(cx, |c| c.set_delay(original)),
            None => return false,
        }
        true
    }
}
