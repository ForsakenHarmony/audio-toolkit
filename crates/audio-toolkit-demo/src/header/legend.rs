use super::{row, setting};
use crate::{
    comparison::signed,
    layout::{Pane, Tile},
    AudioToolkitApp,
};
use audio_toolkit_theme::{ui, THEME};
use audio_toolkit_tiling::DropdownHost;
use audio_toolkit_tiling::Pane as _;
use audio_toolkit_ui::{swatch, Dropdown};
use gpui::{div, prelude::*, rgb, ClickEvent, Context, Div};

impl AudioToolkitApp {
    pub(super) fn legend(&self, tile: Tile, width: f32, cx: &mut Context<Self>) -> Div {
        let pane = tile.pane;
        let c = &self.comparison;
        let coherence = tile
            .settings
            .coherence
            .unwrap_or(c.display.coherence_overlay);
        let mag = pane == Pane::Magnitude;
        let available = (width - if mag { 278. } else { 210. }).max(0.);
        let count = c.visible().count();
        let values = count as f32 * 148. <= available;
        let fit = (available / if values { 148. } else { 91. }) as usize;
        let limit = if fit < count {
            ((available - 50.).max(0.) / 91.) as usize
        } else {
            count
        };
        let keys = row()
            .ml(ui(9.))
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .text_size(ui(THEME.font.compact))
            .children(c.visible().take(limit).map(|id| {
                let trace = c.trace(id);
                let r = c.reading_wrapped(id, c.cursor_hz, tile.settings.wrap);
                let low = r.is_some_and(|r| r.low());
                let value = r
                    .map(|r| {
                        if mag {
                            format!("{} dB", signed(r.db, 2))
                        } else {
                            format!("{}°", signed(r.phase, 1))
                        }
                    })
                    .unwrap_or("—".into());
                row()
                    .id((pane.key(), id))
                    .gap(ui(5.))
                    .flex_none()
                    .rounded(ui(THEME.radius.control))
                    .px(ui(6.))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(THEME.colors.hover)))
                    .child(swatch(c.trace_color(id), low))
                    .child(trace.name.to_string())
                    .when(values, |s| {
                        s.child(
                            div()
                                .w(ui(56.))
                                .text_right()
                                .text_color(rgb(if low {
                                    THEME.colors.muted
                                } else {
                                    c.trace_color(id)
                                }))
                                .child(value),
                        )
                    })
                    .on_mouse_down(gpui::MouseButton::Left, |event, _, cx| {
                        if event.click_count > 1 {
                            cx.stop_propagation();
                        }
                    })
                    .on_click(cx.listener(move |this, e: &ClickEvent, _, cx| {
                        this.edit(cx, |c| c.choose(id, e.modifiers().shift))
                    }))
            }))
            .when(limit < count, |s| {
                s.child(
                    div()
                        .text_color(rgb(THEME.colors.muted))
                        .child(format!("+{} more", count - limit)),
                )
            });
        let scale = if mag {
            Dropdown::new(
                "range",
                "Magnitude range",
                &["±12 dB", "±18 dB", "±24 dB"],
                (tile.settings.range as usize - 12) / 6,
            )
        } else {
            Dropdown::new(
                "wrap",
                "Phase wrap",
                &["±180°", "−360 … 0°"],
                usize::from(tile.settings.wrap == 360.),
            )
        };
        row()
            .flex_1()
            .min_w_0()
            .gap(ui(7.))
            .child(keys)
            .when(mag && width > 245., |s| {
                s.child(
                    row()
                        .id("coherence")
                        .debug_selector(|| "coherence".into())
                        .px(ui(5.))
                        .rounded(ui(THEME.radius.control))
                        .border_1()
                        .border_color(rgb(THEME.colors.strong_border))
                        .text_color(rgb(if coherence {
                            THEME.plot.coherence
                        } else {
                            THEME.colors.value
                        }))
                        .hover(|s| s.bg(rgb(THEME.colors.hover)))
                        .cursor_pointer()
                        .child(if width < 350. { "Coh" } else { "Coherence" })
                        .on_mouse_down(gpui::MouseButton::Left, |e, _, cx| {
                            if e.click_count > 1 {
                                cx.stop_propagation()
                            }
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.workspace
                                .tiling_mut()
                                .edit_settings(tile.id, |t| t.coherence = Some(!coherence));
                            cx.notify();
                        })),
                )
            })
            .when(width > 215. || self.has_open_dropdown(tile.id), |s| {
                s.child(self.dropdown(
                    tile.id,
                    scale,
                    setting(scale.value()),
                    cx,
                    move |this, index, _| {
                        this.workspace.tiling_mut().edit_settings(tile.id, |tile| {
                            if mag {
                                tile.range = [12., 18., 24.][index];
                            } else {
                                tile.wrap = [180., 360.][index];
                            }
                        })
                    },
                ))
            })
    }
}
