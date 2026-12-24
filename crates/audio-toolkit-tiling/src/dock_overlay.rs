use crate::{
    docking::{Kind, Side, Targets},
    Axis, Host, Pane, Rect, Tile, Tiling, Viewport, GUTTER,
};
use audio_toolkit_theme::{ui, with_alpha, THEME};
use gpui::{
    div, prelude::*, rgb, Context, Div, MouseButton, MouseMoveEvent, MouseUpEvent, Pixels, Point,
};

pub(crate) struct DockDrag<P: Pane> {
    tile: Tile<P>,
    start: Point<Pixels>,
    x: f32,
    y: f32,
    copy: bool,
    targets: Option<Targets<P>>,
}

impl<P: Pane> Tiling<P> {
    pub(crate) fn begin_dock(&mut self, tile: Tile<P>, start: Point<Pixels>) {
        self.focus(tile.id);
        self.docking = Some(DockDrag {
            tile,
            start,
            x: 0.,
            y: 0.,
            copy: false,
            targets: None,
        });
    }

    pub(crate) fn refresh_dock_targets(&mut self, viewport: Viewport) {
        let Some(drag) = &mut self.docking else {
            return;
        };
        if drag
            .targets
            .as_ref()
            .is_some_and(|targets| targets.viewport != viewport)
        {
            drag.rebuild_targets(&self.layout, viewport);
        }
    }

    fn dock_move(&mut self, viewport: Viewport, point: Point<Pixels>, copy: bool) {
        let Some(drag) = self.docking.as_mut() else {
            return;
        };
        let delta = point - drag.start;
        if drag.targets.is_none() && f32::from(delta.x).hypot(delta.y.into()) < 5. {
            return;
        }
        drag.x = f32::from(point.x) - GUTTER;
        drag.y = f32::from(point.y) - viewport.top;
        if drag.copy != copy || drag.targets.is_none() {
            drag.copy = copy;
            drag.rebuild_targets(&self.layout, viewport);
        } else if let Some(targets) = &mut drag.targets {
            targets.update(drag.x, drag.y);
        }
    }
}

fn place(r: Rect) -> Div {
    div()
        .absolute()
        .left(ui(r.x))
        .top(ui(r.y))
        .w(ui(r.w))
        .h(ui(r.h))
}

impl<P: Pane> DockDrag<P> {
    fn rebuild_targets(&mut self, layout: &crate::Layout<P>, viewport: Viewport) {
        self.targets = Targets::for_tile(layout, self.tile.id, self.copy, viewport);
        if let Some(targets) = &mut self.targets {
            targets.update(self.x, self.y);
        }
    }

    pub fn lifting(&self, tile: Tile<P>) -> bool {
        self.targets.is_some() && !self.copy && self.tile.id == tile.id
    }

    pub fn layer<H: Host<Pane = P>>(&self, viewport: Viewport, cx: &mut Context<H>) -> Div {
        let workspace = viewport.bounds();
        let layer = viewport
            .drag_layer()
            .cursor_grabbing()
            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, window, cx| {
                if e.dragging() {
                    this.tiling_mut().dock_move(
                        viewport,
                        e.position / audio_toolkit_theme::interface_scale(window),
                        e.modifiers.alt,
                    );
                } else {
                    this.tiling_mut().docking = None;
                }
                cx.notify();
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseUpEvent, window, cx| {
                    this.tiling_mut().dock_move(
                        viewport,
                        e.position / audio_toolkit_theme::interface_scale(window),
                        e.modifiers.alt,
                    );
                    let drag = this.tiling_mut().docking.take();
                    if let Some(target) = drag
                        .as_ref()
                        .and_then(|d| d.targets.as_ref())
                        .and_then(Targets::choice)
                    {
                        this.tiling_mut().replace_layout(target.result.clone());
                    }
                    cx.notify();
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.tiling_mut().docking = None;
                    cx.notify();
                }),
            );
        let Some(targets) = &self.targets else {
            return layer;
        };
        let mut overlay = place(Rect {
            x: GUTTER,
            y: viewport.top,
            ..workspace
        })
        .overflow_hidden();
        if let Some(preview) = targets.preview() {
            overlay = overlay.child(
                place(preview)
                    .rounded(ui(THEME.radius.panel))
                    .border_1()
                    .border_color(rgb(THEME.colors.accent))
                    .bg(with_alpha(THEME.colors.accent, THEME.opacity.dock_preview)),
            );
        }
        if let Some(Kind::Shared(_, edge)) = targets.choice().map(|t| t.kind) {
            overlay = overlay.child(place(edge).bg(rgb(THEME.colors.accent)));
        }
        let label = target_label(targets.choice().map(|t| t.kind));
        let x = badge_left(self.x, self.y, workspace.w, targets.compass_center());
        let badge = div()
            .absolute()
            .left(ui(x))
            .top(ui((self.y - 12.).clamp(4., (workspace.h - 28.).max(4.))))
            .flex()
            .items_center()
            .gap(ui(7.))
            .whitespace_nowrap()
            .px(ui(8.))
            .h(ui(24.))
            .rounded(ui(THEME.radius.menu))
            .border_1()
            .border_color(rgb(THEME.colors.focus()))
            .shadow_md()
            .bg(rgb(THEME.colors.raised))
            .when(self.copy, |s| s.child("Copy ·"))
            .child(self.tile.pane.name())
            .child(div().text_color(rgb(THEME.colors.muted)).child(label));
        layer.child(
            overlay.child(badge).children(
                targets
                    .iter()
                    .enumerate()
                    .map(|(i, t)| target(t.rect, t.kind, targets.selected == Some(i))),
            ),
        )
    }
}

fn target_label(kind: Option<Kind>) -> String {
    let (prefix, side) = match kind {
        None => return "Drop on a target".into(),
        Some(Kind::Shared(Axis::X, _)) => return "Insert column".into(),
        Some(Kind::Shared(Axis::Y, _)) => return "Insert row".into(),
        Some(Kind::Outer(side)) => ("Workspace", side),
        Some(Kind::Compass(side)) => ("Split", side),
    };
    let direction = match side {
        Side::Top => "Above",
        Side::Bottom => "Below",
        Side::Right => "Right",
        Side::Left => "Left",
    };
    format!("{prefix} · {direction}")
}

// Keep the badge clear of the compass even when approaching it from the left.
fn badge_left(x: f32, y: f32, width: f32, compass: Option<(f32, f32)>) -> f32 {
    const COMPASS_CLEARANCE: (f32, f32) = (95., 82.);
    const COMPASS_OFFSET: f32 = 67.;
    const POINTER_OFFSET: f32 = 22.;
    const BADGE_WIDTH: f32 = 200.;
    let (center, offset) = compass
        .filter(|&(cx, cy)| {
            (x - cx).abs() < COMPASS_CLEARANCE.0 && (y - cy).abs() < COMPASS_CLEARANCE.1
        })
        .map_or((x, POINTER_OFFSET), |(cx, _)| (cx, COMPASS_OFFSET));
    if center + offset + BADGE_WIDTH > width {
        (center - offset - BADGE_WIDTH).max(4.)
    } else {
        center + offset
    }
}

fn target(rect: Rect, kind: Kind, selected: bool) -> Div {
    let c = &THEME.colors;
    let color = if selected { c.selected_text() } else { c.muted };
    let frame = place(rect)
        .debug_selector(move || format!("dock-{kind:?}"))
        .flex()
        .items_center()
        .justify_center()
        .shadow_md()
        .rounded(ui(THEME.radius.group))
        .border_1()
        .border_color(rgb(color))
        .bg(rgb(if selected { c.focus() } else { c.surface }));
    match kind {
        Kind::Outer(side) => {
            let bar = div().rounded(ui(THEME.radius.small)).bg(rgb(if selected {
                color
            } else {
                c.accent
            }));
            frame.child(if side.axis() == Axis::X {
                bar.w(ui(4.)).h(ui(49.))
            } else {
                bar.h(ui(4.)).w(ui(49.))
            })
        }
        Kind::Shared(axis, _) => frame
            .p(ui(3.))
            .gap(ui(3.))
            .when(axis == Axis::Y, |s| s.flex_col())
            .children((0..2).map(|_| {
                div()
                    .flex_1()
                    .when(axis == Axis::X, |s| s.h_full())
                    .when(axis == Axis::Y, |s| s.w_full())
                    .border_1()
                    .border_color(rgb(color))
                    .rounded(ui(THEME.radius.small))
                    .bg(rgb(if selected { color } else { c.hover }))
            })),
        Kind::Compass(side) => {
            let size = rect.w * 0.68;
            let block = div().rounded(ui(THEME.radius.compass_mark)).bg(rgb(color));
            frame.child(
                div()
                    .size(ui(size))
                    .flex()
                    .when(side.axis() == Axis::Y, |s| s.flex_col())
                    .when(!side.before(), |s| s.justify_end())
                    .border_1()
                    .border_color(rgb(color))
                    .rounded(ui(THEME.radius.small))
                    .p(ui(2.))
                    .child(if side.axis() == Axis::X {
                        block.w(ui(size * 0.33)).h_full()
                    } else {
                        block.h(ui(size * 0.33)).w_full()
                    }),
            )
        }
    }
}
