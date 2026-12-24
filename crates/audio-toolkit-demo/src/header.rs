use audio_toolkit_tiling::DropdownHost;
mod legend;
use crate::{
    layout::{Pane, Rect, Tile},
    AudioToolkitApp,
};
use audio_toolkit_theme::{ui, THEME};
use audio_toolkit_tiling::header::{badge, compact_setting, row, setting, COMPACT_WIDTH};
use audio_toolkit_ui::{swatch, Dropdown};
use gpui::{div, prelude::*, rgb, Context, Div};

impl AudioToolkitApp {
    pub(crate) fn header(&self, head: Div, tile: Tile, rect: Rect, cx: &mut Context<Self>) -> Div {
        if rect.w <= COMPACT_WIDTH && !self.has_open_dropdown(tile.id) {
            return head.child(div().flex_1());
        }
        let pane = tile.pane;
        let id = tile.id;
        let c = &self.comparison;
        let wide = rect.w >= 475.;
        match pane {
            Pane::Magnitude | Pane::Phase => head.child(self.legend(tile, rect.w, cx)),
            Pane::Rta => {
                const LABELS: &[&str] = &["1/3 oct", "1/6 oct", "1/12 oct"];
                let selected = match tile.settings.banding {
                    3 => 0,
                    6 => 1,
                    _ => 2,
                };
                let age = self.history.age();
                let status = if age > 0. {
                    format!("−{age:.1} s")
                } else if self.transport.stopped() {
                    "Held".into()
                } else {
                    "Live".into()
                };
                head.child(badge(status))
                    .when(rect.w > 330., |s| s.child("Input spectrum · dBFS"))
                    .child(self.dropdown(
                        id,
                        Dropdown::new("banding", "Spectrum banding", LABELS, selected),
                        setting(LABELS[selected]).ml(ui(7.)),
                        cx,
                        move |this, index, _| {
                            this.workspace
                                .tiling_mut()
                                .edit_settings(id, |t| t.banding = [3, 6, 12][index])
                        },
                    ))
            }
            Pane::History => {
                const LABELS: &[&str] = &["5 s", "10 s", "20 s"];
                let h = &self.history;
                let selected = if h.span == 5. {
                    0
                } else if h.span == 10. {
                    1
                } else {
                    2
                };
                let time = if h.back > 0. {
                    format!("−{:.1} s", h.age())
                } else if self.transport.stopped() {
                    "Held".to_string()
                } else {
                    "Now".to_string()
                };
                head.child(div().flex_1())
                    .when(rect.w > 350., |s| {
                        s.child(
                            row().gap(ui(7.)).child(time).child(
                                div()
                                    .text_color(rgb(THEME.colors.muted))
                                    .child(h.level(c.cursor_hz)),
                            ),
                        )
                    })
                    .when(wide, |s| {
                        s.child(
                            row()
                                .ml(ui(6.))
                                .pl(ui(9.))
                                .h(ui(12.))
                                .border_l_1()
                                .border_color(rgb(THEME.colors.hover))
                                .text_color(rgb(THEME.colors.muted))
                                .gap(ui(5.))
                                .child("−85")
                                .child(crate::history::ramp())
                                .child("−25 dBFS"),
                        )
                    })
                    .child(self.dropdown(
                        id,
                        Dropdown::new(
                            "history-span",
                            "Spectrograph history duration",
                            LABELS,
                            selected,
                        ),
                        compact_setting(LABELS[selected]).ml(ui(10.)),
                        cx,
                        |this, index, _| this.history.zoom([5., 10., 20.][index]),
                    ))
            }
            Pane::Impulse => {
                const LABELS: &[&str] = &["Ref zoom", "6 ms", "12 ms", "24 ms"];
                const DURATIONS: [Option<u8>; 4] = [None, Some(6), Some(12), Some(24)];
                let selected = DURATIONS
                    .iter()
                    .position(|&duration| {
                        duration == c.impulse_duration(tile.settings.impulse_duration)
                    })
                    .unwrap_or(0);
                head.when(rect.w > 260., |h| {
                    h.child(row().gap(ui(7.)).ml(ui(5.)).children(
                        c.visible().take(2).enumerate().map(|(i, id)| {
                            let color = c.trace_color(id);
                            row()
                                .gap(ui(3.))
                                .text_color(rgb(color))
                                .child(swatch(color, false))
                                .child(if i == 0 { "A" } else { "B" })
                        }),
                    ))
                })
                .child(div().flex_1())
                .when(rect.w > 218. || self.has_open_dropdown(id), |s| {
                    s.child(self.dropdown(
                        id,
                        Dropdown::new("duration", "Impulse time range", LABELS, selected),
                        compact_setting(LABELS[selected]),
                        cx,
                        move |this, index, _| {
                            this.workspace
                                .tiling_mut()
                                .edit_settings(id, |t| t.impulse_duration = DURATIONS[index]);
                        },
                    ))
                })
            }
            _ => {
                let status = match pane {
                    Pane::Project => format!("{} shown", c.visible().count()),
                    Pane::Inspector if c.a() == 0 && self.transport.stopped() => "Held".into(),
                    Pane::Inspector => if c.a() == 0 {
                        "Live"
                    } else {
                        c.trace(c.a()).source.as_ref()
                    }
                    .to_string(),
                    Pane::Live if !self.transport.generated => "Hold".into(),
                    Pane::Live if self.transport.paused => "Paused".into(),
                    Pane::Live => "Demo".into(),
                    _ => String::new(),
                };
                head.child(badge(status).text_color(rgb(THEME.colors.value)))
            }
        }
    }
}
