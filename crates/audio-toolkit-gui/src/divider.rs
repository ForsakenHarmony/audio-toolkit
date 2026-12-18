use crate::{
    layout::{Axis, Divider},
    metrics::{FOOTER_HEIGHT, GUTTER, TITLE_BAR_HEIGHT},
    AudioToolkitApp,
};
use audio_toolkit_ui::theme::THEME;
use gpui::{
    div, prelude::*, px, rgb, Context, CursorStyle, Div, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, Window,
};

#[derive(Clone, Copy)]
pub(crate) struct Resize {
    divider: Divider,
    start: Point<Pixels>,
    moved: bool,
}

fn cursor(axis: Axis) -> CursorStyle {
    match axis {
        Axis::X => CursorStyle::ResizeLeftRight,
        Axis::Y => CursorStyle::ResizeUpDown,
    }
}

impl AudioToolkitApp {
    pub(crate) fn divider(&self, divider: Divider, cx: &mut Context<Self>) -> impl IntoElement {
        let moving = self.resize.is_some_and(|r| r.divider.id == divider.id);
        // Extend the hit target two pixels into each neighbor, leaving the painted gutter unchanged.
        let (dx, dy) = match divider.axis {
            Axis::X => (2., 0.),
            Axis::Y => (0., 2.),
        };
        let rect = divider.rect;
        div()
            .id(format!("divider-{:?}", divider.id))
            .debug_selector(move || format!("divider-{:?}", divider.id))
            .absolute()
            .left(px(rect.x - dx))
            .top(px(rect.y - dy))
            .w(px(rect.w + 2. * dx))
            .h(px(rect.h + 2. * dy))
            .px(px(dx))
            .py(px(dy))
            .occlude()
            .cursor(cursor(divider.axis))
            .group("divider")
            .child(
                div()
                    .size_full()
                    .rounded(px(THEME.radius.small))
                    .when(moving, |s| s.bg(rgb(THEME.colors.accent)))
                    .group_hover("divider", |s| s.bg(rgb(THEME.colors.accent))),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    if event.click_count == 2 {
                        this.workspace.remember();
                        this.workspace.layout_mut().reset_divider(divider.id);
                    } else {
                        this.resize = Some(Resize {
                            divider,
                            start: event.position,
                            moved: false,
                        });
                    }
                    cx.notify();
                }),
            )
    }

    /// Keep the drag active over neighboring panes without scrubbing their plots.
    pub(crate) fn resize_layer(&self, resize: Resize, cx: &mut Context<Self>) -> Div {
        div()
            .absolute()
            .left(px(-GUTTER))
            .right(px(-GUTTER))
            .top(px(-TITLE_BAR_HEIGHT))
            .bottom(px(-FOOTER_HEIGHT))
            .occlude()
            .cursor(cursor(resize.divider.axis))
            .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                if event.dragging() {
                    let delta = event.position - resize.start;
                    if let Some(r) = &mut this.resize {
                        if !r.moved {
                            r.moved = true;
                            this.workspace.remember();
                        }
                    }
                    this.workspace.layout_mut().resize(
                        resize.divider,
                        match resize.divider.axis {
                            Axis::X => delta.x.into(),
                            Axis::Y => delta.y.into(),
                        },
                    );
                } else {
                    this.resize = None;
                }
                cx.notify();
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::finish_resize))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::finish_resize))
    }

    fn finish_resize(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.resize = None;
        cx.notify();
    }
}
