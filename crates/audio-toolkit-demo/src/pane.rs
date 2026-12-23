use crate::{
    layout::{Pane, Rect, Tile},
    plots, AudioToolkitApp,
};
use gpui::{prelude::*, Context, Div, Window};

impl AudioToolkitApp {
    pub(crate) fn cursor_surface(&self, rect: Rect, cx: &mut Context<Self>) -> Div {
        audio_toolkit_plots::cursor_surface(
            self.comparison.pinned,
            move |x| rect.x_fraction(x.into()),
            cx,
            |this, hz, pinned, cx| {
                this.edit(cx, |c| {
                    c.cursor_hz = hz;
                    c.pinned = pinned;
                });
            },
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
            Pane::Transfer => frame.child(self.transfer(tile.id, window, cx)),
            Pane::Live => frame.child(self.live(window, cx)),
            Pane::Project => frame.child(self.project(tile.id, rect.w <= 224., cx)),
            Pane::Inspector => frame.child(self.inspector(rect.w, rect.h, cx)),
            Pane::History => frame.child(self.history_view(tile.id, rect, cx)),
        }
    }
}
