use crate::{
    comparison::frequency_at,
    layout::{Pane, Rect, Tile},
    metrics::*,
    plots, AudioToolkitApp,
};
use audio_toolkit_ui::theme::THEME;
use gpui::{
    div, prelude::*, px, rgb, Context, Div, MouseButton, MouseDownEvent, MouseMoveEvent, Window,
};

impl AudioToolkitApp {
    pub(crate) fn cursor_surface(&self, rect: Rect, cx: &mut Context<Self>) -> Div {
        let at = move |x: gpui::Pixels| {
            frequency_at(((f32::from(x) - GUTTER - rect.x) / rect.w).clamp(0., 1.))
        };
        div()
            .cursor(gpui::CursorStyle::Crosshair)
            .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                if !this.comparison.pinned && !event.dragging() {
                    this.edit(cx, |c| c.cursor_hz = at(event.position.x));
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    this.edit(cx, |c| {
                        c.cursor_hz = at(event.position.x);
                        c.pinned = !c.pinned;
                    });
                }),
            )
    }

    pub(crate) fn pane(
        &self,
        tile: Tile,
        rect: Rect,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pane = tile.pane;
        let active = Some(tile.id) == self.workspace.layout().focused;
        let mut frame = div()
            .id((pane.key(), tile.id.0))
            .when(
                self.docking.as_ref().is_some_and(|drag| drag.lifting(tile)),
                |s| s.opacity(THEME.opacity.lifted_tile),
            )
            .debug_selector(move || format!("pane-{}", pane.key()))
            .absolute()
            .left(px(rect.x))
            .top(px(rect.y))
            .w(px(rect.w))
            .h(px(rect.h))
            .rounded(px(THEME.radius.panel))
            .bg(rgb(THEME.colors.panel))
            .overflow_hidden()
            .flex()
            .flex_col()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    if !window.default_prevented() {
                        window.focus(&this.focus_handle, cx);
                    }
                    this.workspace.layout_mut().focused = Some(tile.id);
                    cx.notify()
                }),
            );
        frame = match pane {
            Pane::Magnitude | Pane::Phase | Pane::Rta => {
                let graph = match pane {
                    Pane::Magnitude => {
                        plots::magnitude_plot(self.comparison.clone(), tile).into_any_element()
                    }
                    Pane::Phase => {
                        plots::phase_plot(self.comparison.clone(), tile.wrap).into_any_element()
                    }
                    _ => plots::rta_plot(self.comparison.clone(), &self.history, tile.banding)
                        .into_any_element(),
                };
                frame.child(self.cursor_surface(rect, cx).size_full().child(graph))
            }
            Pane::Impulse => frame.child(plots::impulse_plot(
                &self.comparison,
                rect.w,
                tile.impulse_duration,
            )),
            Pane::Transfer => frame
                .pt(px(TILE_HEADER_HEIGHT))
                .child(self.transfer(tile.id, window, cx)),
            Pane::Live => frame
                .pt(px(TILE_HEADER_HEIGHT))
                .child(self.live(window, cx)),
            Pane::Project => {
                frame
                    .pt(px(TILE_HEADER_HEIGHT))
                    .child(self.project(tile.id, rect.w <= 224., cx))
            }
            Pane::Inspector => frame
                .pt(px(TILE_HEADER_HEIGHT))
                .child(self.inspector(rect.w, rect.h, cx)),
            Pane::History => frame.child(self.history_view(tile.id, rect, cx)),
        };
        frame.child(self.header(tile, rect, cx)).child(
            div()
                .absolute()
                .inset_0()
                .rounded(px(THEME.radius.panel))
                .border_1()
                .border_color(rgb(if active {
                    THEME.colors.focus()
                } else {
                    THEME.colors.border
                })),
        )
    }
}
