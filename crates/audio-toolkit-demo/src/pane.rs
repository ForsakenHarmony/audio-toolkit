use crate::{
    comparison::frequency_at,
    layout::{Pane, Rect, Tile},
    plots, AudioToolkitApp,
};
use audio_toolkit_tiling::{GUTTER, TILE_HEADER_HEIGHT};
use gpui::{
    div, prelude::*, px, Context, Div, MouseButton, MouseDownEvent, MouseMoveEvent, Window,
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
        frame: gpui::Stateful<Div>,
        tile: Tile,
        rect: Rect,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let pane = tile.pane;
        match pane {
            Pane::Magnitude | Pane::Phase | Pane::Rta => {
                let graph = match pane {
                    Pane::Magnitude => {
                        plots::magnitude_plot(self.comparison.clone(), tile).into_any_element()
                    }
                    Pane::Phase => plots::phase_plot(self.comparison.clone(), tile.settings.wrap)
                        .into_any_element(),
                    _ => plots::rta_plot(
                        self.comparison.clone(),
                        &self.history,
                        tile.settings.banding,
                    )
                    .into_any_element(),
                };
                frame.child(self.cursor_surface(rect, cx).size_full().child(graph))
            }
            Pane::Impulse => frame.child(plots::impulse_plot(
                &self.comparison,
                rect.w,
                tile.settings.impulse_duration,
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
        }
    }
}
