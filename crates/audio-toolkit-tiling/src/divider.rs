use crate::{Axis, Divider, Host, SplitId, Viewport};
use audio_toolkit_theme::{ui, THEME};
use gpui::{
    div, prelude::*, px, rgb, Context, CursorStyle, Div, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, Window,
};

#[derive(Clone, Copy)]
pub(crate) struct Resize {
    pub(crate) id: SplitId,
    offset: Point<Pixels>,
    moved: bool,
}

fn cursor(axis: Axis) -> CursorStyle {
    match axis {
        Axis::X => CursorStyle::ResizeLeftRight,
        Axis::Y => CursorStyle::ResizeUpDown,
    }
}

impl<H: Host> Dividers for H {}
pub(crate) trait Dividers: Host {
    fn divider(&self, divider: Divider, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let moving = self.tiling().resize.is_some_and(|r| r.id == divider.id);
        // Extend the hit target two pixels into each neighbor, leaving the painted gutter unchanged.
        let (dx, dy) = match divider.axis {
            Axis::X => (2., 0.),
            Axis::Y => (0., 2.),
        };
        let rect = divider.rect;
        div()
            .id(divider.id.selector())
            .debug_selector(move || divider.id.selector())
            .absolute()
            .left(ui(rect.x - dx))
            .top(ui(rect.y - dy))
            .w(ui(rect.w + 2. * dx))
            .h(ui(rect.h + 2. * dy))
            .px(ui(dx))
            .py(ui(dy))
            .occlude()
            .cursor(cursor(divider.axis))
            .group("divider")
            .child(
                div()
                    .size_full()
                    .rounded(ui(THEME.radius.small))
                    .when(moving, |s| s.bg(rgb(THEME.colors.accent)))
                    .group_hover("divider", |s| s.bg(rgb(THEME.colors.accent))),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    if event.click_count == 2 {
                        this.tiling_mut()
                            .edit_layout(|layout| layout.reset_divider(divider));
                    } else {
                        this.tiling_mut().resize = Some(Resize {
                            id: divider.id,
                            offset: event.position / audio_toolkit_theme::interface_scale(window)
                                - gpui::point(px(rect.x), px(rect.y)),
                            moved: false,
                        });
                    }
                    cx.notify();
                }),
            )
    }

    /// Keep the drag active without sending pointer events to neighboring panes.
    fn resize_layer(&self, divider: Divider, viewport: Viewport, cx: &mut Context<Self>) -> Div {
        viewport
            .drag_layer()
            .cursor(cursor(divider.axis))
            .on_mouse_move(
                cx.listener(move |this, event: &MouseMoveEvent, window, cx| {
                    if event.dragging() {
                        let tiling = this.tiling_mut();
                        let Some(active) = &mut tiling.resize else {
                            return;
                        };
                        let origin = gpui::point(px(divider.rect.x), px(divider.rect.y));
                        let delta = event.position / audio_toolkit_theme::interface_scale(window)
                            - active.offset
                            - origin;
                        let previous = (!active.moved).then(|| tiling.layout.clone());
                        let changed = tiling.layout.resize(
                            divider,
                            match divider.axis {
                                Axis::X => delta.x.into(),
                                Axis::Y => delta.y.into(),
                            },
                        );
                        if let Some(previous) = previous.filter(|_| changed) {
                            active.moved = true;
                            tiling.remember(previous);
                        }
                    } else {
                        this.tiling_mut().resize = None;
                    }
                    cx.notify();
                }),
            )
            .on_mouse_up(MouseButton::Left, cx.listener(Self::finish_resize))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::finish_resize))
    }

    fn finish_resize(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.tiling_mut().resize = None;
        cx.notify();
    }
}

impl SplitId {
    fn selector(self) -> String {
        match self {
            Self::Named(name) => format!("divider-{name}"),
            Self::Custom(id) => format!("divider-Custom({id})"),
        }
    }
}
