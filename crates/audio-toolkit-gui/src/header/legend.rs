use super::{row, setting};
use crate::plots::trace_color;
use crate::{comparison::signed, inspector::swatch, layout::Pane, AudioToolkitApp};
use audio_toolkit_ui::theme::THEME;
use audio_toolkit_ui::Dropdown;
use gpui::{div, prelude::*, px, rgb, ClickEvent, Context, Div};

impl AudioToolkitApp {
    pub(super) fn legend(&self, pane: Pane, width: f32, cx: &mut Context<Self>) -> Div {
        let c = &self.comparison;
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
            .ml(px(9.))
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .text_size(px(THEME.font.compact))
            .children(c.visible().take(limit).map(|id| {
                let trace = c.trace(id);
                let r = c.current(id);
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
                    .gap(px(5.))
                    .flex_none()
                    .rounded(px(THEME.radius.control))
                    .px(px(6.))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(THEME.colors.hover)))
                    .child(swatch(trace_color(id), low))
                    .child(trace.name.to_string())
                    .when(values, |s| {
                        s.child(
                            div()
                                .w(px(56.))
                                .text_right()
                                .text_color(rgb(if low {
                                    THEME.colors.muted
                                } else {
                                    trace_color(id)
                                }))
                                .child(value),
                        )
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
                (c.display.range as usize - 12) / 6,
            )
        } else {
            Dropdown::new(
                "wrap",
                "Phase wrap",
                &["±180°", "−360 … 0°"],
                usize::from(c.display.wrap == 360.),
            )
        };
        row()
            .flex_1()
            .min_w_0()
            .gap(px(7.))
            .child(keys)
            .when(mag, |s| {
                s.child(
                    row()
                        .id("coherence")
                        .debug_selector(|| "coherence".into())
                        .px(px(5.))
                        .rounded(px(THEME.radius.control))
                        .border_1()
                        .border_color(rgb(THEME.plot.coherence_border))
                        .text_color(rgb(if c.display.coherence_overlay {
                            THEME.plot.coherence
                        } else {
                            THEME.plot.coherence_off
                        }))
                        .hover(|s| s.bg(rgb(THEME.colors.hover)))
                        .cursor_pointer()
                        .child(if width < 350. { "Coh" } else { "Coherence" })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.edit(cx, |c| {
                                c.display.coherence_overlay = !c.display.coherence_overlay
                            })
                        })),
                )
            })
            .child(self.dropdown(
                scale,
                setting(scale.value()).px(px(3.)),
                cx,
                move |this, index, cx| {
                    this.edit(cx, |c| {
                        if mag {
                            c.display.range = [12., 18., 24.][index];
                        } else {
                            c.display.wrap = [180., 360.][index];
                        }
                    })
                },
            ))
    }
}
