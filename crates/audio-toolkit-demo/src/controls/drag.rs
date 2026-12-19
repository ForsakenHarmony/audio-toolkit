use crate::AudioToolkitApp;
use gpui::{
    prelude::*, px, Bounds, Context, Div, MouseButton, MouseMoveEvent, MouseUpEvent, Pixels, Window,
};

#[derive(Clone, Copy)]
pub(crate) enum Drag {
    Level {
        bounds: Bounds<Pixels>,
        original: i32,
    },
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
        root.on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
            if !event.dragging() {
                this.drag = None;
                cx.notify();
                return;
            }
            match drag {
                Drag::Level { bounds, .. } => this.adjust_level(event.position.x, bounds, cx),
                Drag::Delay {
                    start,
                    original,
                    step,
                    moved,
                } => {
                    let dx = event.position.x - start;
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
                }
            }
        }))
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
            Some(Drag::Level { original, .. }) => self.transport.set_level(original),
            Some(Drag::Delay { original, .. }) => self.edit(cx, |c| c.set_delay(original)),
            None => return false,
        }
        true
    }
}
