use crate::{
    layout::{
        docking::{Kind, Side, Targets},
        Axis, Rect, Tile,
    },
    metrics::{FOOTER_HEIGHT, GUTTER, TITLE_BAR_HEIGHT},
    AudioToolkitApp,
};
use audio_toolkit_ui::theme::{with_alpha, THEME};
use gpui::{
    div, prelude::*, px, rgb, Context, Div, MouseButton, MouseMoveEvent, MouseUpEvent, Pixels,
    Point,
};

pub(crate) struct DockDrag {
    tile: Tile,
    start: Point<Pixels>,
    x: f32,
    y: f32,
    copy: bool,
    targets: Option<Targets>,
}

impl AudioToolkitApp {
    pub(crate) fn begin_dock(&mut self, tile: Tile, start: Point<Pixels>, cx: &mut Context<Self>) {
        self.workspace.layout_mut().focused = Some(tile.id);
        self.docking = Some(DockDrag {
            tile,
            start,
            x: 0.,
            y: 0.,
            copy: false,
            targets: None,
        });
        cx.notify();
    }

    fn dock_move(&mut self, workspace: Rect, point: Point<Pixels>, copy: bool) {
        let Some(drag) = self.docking.as_mut() else {
            return;
        };
        let delta = point - drag.start;
        if drag.targets.is_none() && f32::from(delta.x).hypot(delta.y.into()) < 5. {
            return;
        }
        if drag.copy != copy || drag.targets.is_none() {
            drag.copy = copy;
            drag.targets = Some(Targets::new(
                self.workspace.layout(),
                drag.tile,
                copy,
                workspace,
            ));
        }
        drag.x = f32::from(point.x) - GUTTER;
        drag.y = f32::from(point.y) - TITLE_BAR_HEIGHT;
        if let Some(t) = &mut drag.targets {
            t.update(drag.x, drag.y);
        }
    }
}

fn place(r: Rect) -> Div {
    div()
        .absolute()
        .left(px(r.x))
        .top(px(r.y))
        .w(px(r.w))
        .h(px(r.h))
}

impl DockDrag {
    pub fn lifting(&self, tile: Tile) -> bool {
        self.targets.is_some() && !self.copy && self.tile.id == tile.id
    }

    pub fn layer(&self, workspace: Rect, cx: &mut Context<AudioToolkitApp>) -> Div {
        let layer = div()
            .absolute()
            .left(px(-GUTTER))
            .right(px(-GUTTER))
            .top(px(-TITLE_BAR_HEIGHT))
            .bottom(px(-FOOTER_HEIGHT))
            .occlude()
            .cursor_grabbing()
            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                if e.dragging() {
                    this.dock_move(workspace, e.position, e.modifiers.alt);
                } else {
                    this.docking = None;
                }
                cx.notify();
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseUpEvent, _, cx| {
                    this.dock_move(workspace, e.position, e.modifiers.alt);
                    let drag = this.docking.take();
                    if let Some(target) = drag
                        .as_ref()
                        .and_then(|d| d.targets.as_ref())
                        .and_then(Targets::choice)
                    {
                        this.workspace.remember();
                        *this.workspace.layout_mut() = target.result.clone();
                    }
                    cx.notify();
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.docking = None;
                    cx.notify();
                }),
            );
        let Some(targets) = &self.targets else {
            return layer;
        };
        let mut overlay = place(Rect {
            x: GUTTER,
            y: TITLE_BAR_HEIGHT,
            ..workspace
        })
        .overflow_hidden();
        if let Some(preview) = targets.preview() {
            overlay = overlay.child(
                place(preview)
                    .rounded(px(THEME.radius.panel))
                    .border_1()
                    .border_color(rgb(THEME.colors.accent))
                    .bg(with_alpha(THEME.colors.accent, 0.16)),
            );
        }
        if let Some(Kind::Shared(_, edge)) = targets.choice().map(|t| t.kind) {
            overlay = overlay.child(place(edge).bg(rgb(THEME.colors.accent)));
        }
        let label = match targets.choice().map(|t| t.kind) {
            None => "Drop on a target",
            Some(Kind::Outer(side)) => match side {
                Side::Top => "Workspace · Above",
                Side::Bottom => "Workspace · Below",
                Side::Right => "Workspace · Right",
                Side::Left => "Workspace · Left",
            },
            Some(Kind::Compass(side)) => match side {
                Side::Top => "Split · Above",
                Side::Bottom => "Split · Below",
                Side::Right => "Split · Right",
                Side::Left => "Split · Left",
            },
            Some(Kind::Shared(Axis::X, _)) => "Insert column",
            Some(Kind::Shared(Axis::Y, _)) => "Insert row",
        };
        // Keep the label clear of the compass even when approaching it from the left.
        let (center, offset) = targets
            .compass_center()
            .filter(|&(x, y)| (self.x - x).abs() < 95. && (self.y - y).abs() < 82.)
            .map_or((self.x, 22.), |(x, _)| (x, 67.));
        let x = if center + offset + 200. > workspace.w {
            (center - offset - 200.).max(4.)
        } else {
            center + offset
        };
        let badge = div()
            .absolute()
            .left(px(x))
            .top(px((self.y - 12.).clamp(4., (workspace.h - 28.).max(4.))))
            .flex()
            .items_center()
            .gap(px(7.))
            .whitespace_nowrap()
            .px(px(8.))
            .h(px(24.))
            .rounded(px(THEME.radius.menu))
            .border_1()
            .border_color(rgb(THEME.colors.focus()))
            .shadow_md()
            .bg(rgb(THEME.chrome.menu))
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

fn target(rect: Rect, kind: Kind, selected: bool) -> Div {
    let c = &THEME.colors;
    let color = if selected { c.selected_text() } else { c.muted };
    let frame = place(rect)
        .debug_selector(move || format!("dock-{kind:?}"))
        .flex()
        .items_center()
        .justify_center()
        .shadow_md()
        .rounded(px(THEME.radius.group))
        .border_1()
        .border_color(rgb(color))
        .bg(rgb(if selected { c.focus() } else { c.surface }));
    match kind {
        Kind::Outer(side) => {
            let bar = div().rounded(px(THEME.radius.small)).bg(rgb(if selected {
                color
            } else {
                c.accent
            }));
            frame.child(if side.axis() == Axis::X {
                bar.w(px(4.)).h(px(49.))
            } else {
                bar.h(px(4.)).w(px(49.))
            })
        }
        Kind::Shared(axis, _) => frame
            .p(px(3.))
            .gap(px(3.))
            .when(axis == Axis::Y, |s| s.flex_col())
            .children((0..2).map(|_| {
                div()
                    .flex_1()
                    .when(axis == Axis::X, |s| s.h_full())
                    .when(axis == Axis::Y, |s| s.w_full())
                    .border_1()
                    .border_color(rgb(color))
                    .rounded(px(THEME.radius.small))
                    .bg(rgb(if selected { color } else { c.hover }))
            })),
        Kind::Compass(side) => {
            let size = rect.w * 0.68;
            let block = div().rounded(px(1.)).bg(rgb(color));
            frame.child(
                div()
                    .size(px(size))
                    .flex()
                    .when(side.axis() == Axis::Y, |s| s.flex_col())
                    .when(!side.before(), |s| s.justify_end())
                    .border_1()
                    .border_color(rgb(color))
                    .rounded(px(THEME.radius.small))
                    .p(px(2.))
                    .child(if side.axis() == Axis::X {
                        block.w(px(size * 0.33)).h_full()
                    } else {
                        block.h(px(size * 0.33)).w_full()
                    }),
            )
        }
    }
}
