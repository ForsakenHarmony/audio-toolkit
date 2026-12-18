mod legend;
use crate::plots::trace_color;
use crate::{
    inspector::swatch,
    layout::{Pane, Rect, Tile},
    metrics::*,
    AudioToolkitApp,
};
use audio_toolkit_ui::theme::THEME;
use audio_toolkit_ui::Dropdown;
use gpui::{div, prelude::*, px, rgb, svg, Context, Div, IntoElement};

const DOWN: &[u8] = include_bytes!("../assets/icons/pane-down.svg");

fn row() -> Div {
    div().flex().items_center().h(px(18.)).whitespace_nowrap()
}
fn down(active: bool) -> impl IntoElement {
    svg()
        .data(DOWN)
        .size(px(9.))
        .flex_none()
        .text_color(rgb(if active {
            THEME.colors.accent
        } else {
            THEME.colors.muted
        }))
}

fn setting(value: &'static str) -> Div {
    row()
        .gap(px(4.))
        .rounded(px(THEME.radius.control))
        .child(value)
        .child(down(false))
}

fn grip() -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .children((0..3).map(|_| {
            div().flex().gap(px(2.)).children(
                (0..2).map(|_| div().size(px(2.)).rounded_full().bg(rgb(THEME.chrome.grip))),
            )
        }))
}

impl AudioToolkitApp {
    pub(crate) fn header(&self, tile: Tile, rect: Rect, cx: &mut Context<Self>) -> Div {
        let pane = tile.pane;
        let id = tile.id;
        let c = &self.comparison;
        let active = self.workspace.layout().focused == Some(id);
        let max = self.workspace.layout().maximized.is_some();
        let wide = rect.w >= 475.;
        let grip = row()
            .id(("grip", id.0))
            .debug_selector(move || format!("grip-{}", pane.key()))
            .w(px(16.))
            .flex_none()
            .justify_center()
            .child(grip())
            .when(!max, |s| {
                s.cursor_grab().on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(move |this, e: &gpui::MouseDownEvent, _, cx| {
                        if e.click_count == 1 {
                            this.begin_dock(tile, e.position, cx);
                        }
                    }),
                )
            });
        let name = row()
            .id(("name", id.0))
            .debug_selector(move || format!("name-{}", pane.key()))
            .h_full()
            .gap(px(5.))
            .pl(px(2.))
            .pr(px(6.))
            .min_w_0()
            .rounded(px(THEME.radius.control))
            .hover(|s| s.bg(rgb(THEME.colors.hover)))
            .cursor_pointer()
            .when(wide && matches!(pane, Pane::Magnitude | Pane::Phase), |s| {
                s.min_w(px(83.4))
            })
            .child(div().min_w_0().truncate().child(pane.name()))
            .child(down(active))
            .on_mouse_down(gpui::MouseButton::Left, |event, _, cx| {
                if event.click_count > 1 {
                    cx.stop_propagation()
                }
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.picker = (this.picker != Some(id)).then_some(id);
                cx.notify();
            }));
        let head = row()
            .absolute()
            .top_0()
            .left_0()
            .w_full()
            .h(px(HEADER))
            .occlude()
            .px(px(3.))
            .child(grip)
            .child(name)
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(move |this, e: &gpui::MouseDownEvent, window, cx| {
                    window.prevent_default();
                    this.open_tile_menu(tile, e.position, window, cx);
                }),
            )
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                    if event.click_count == 2 {
                        this.workspace.layout_mut().toggle_maximize(id);
                        this.picker = None;
                        cx.notify();
                    }
                }),
            );
        let head = if rect.w <= 180. {
            head.child(div().flex_1())
        } else {
            match pane {
                Pane::Magnitude | Pane::Phase => head.child(self.legend(tile, rect.w, cx)),
                Pane::Rta => {
                    const LABELS: &[&str] = &["1/3 oct", "1/6 oct", "1/12 oct"];
                    let selected = match tile.banding {
                        3 => 0,
                        6 => 1,
                        _ => 2,
                    };
                    let age = self.history.age();
                    let badge = if age > 0. {
                        format!("−{age:.1} s")
                    } else if self.transport.stopped() {
                        "Held".into()
                    } else {
                        "Live".into()
                    };
                    head.child(
                        div()
                            .flex_1()
                            .text_right()
                            .pr(px(6.))
                            .text_color(rgb(THEME.colors.muted))
                            .min_w_0()
                            .truncate()
                            .child(badge),
                    )
                    .when(rect.w > 330., |s| s.child("Input spectrum · dBFS"))
                    .child(self.dropdown(
                        id,
                        Dropdown::new("banding", "Spectrum banding", LABELS, selected),
                        setting(LABELS[selected]).ml(px(7.)).px(px(3.)),
                        cx,
                        move |this, index, _| {
                            this.workspace
                                .layout_mut()
                                .edit_tile(id, |t| t.banding = [3, 6, 12][index])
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
                                row().gap(px(7.)).child(time).child(
                                    div()
                                        .text_color(rgb(THEME.colors.muted))
                                        .child(h.level(c.cursor_hz)),
                                ),
                            )
                        })
                        .when(wide, |s| {
                            s.child(
                                row()
                                    .ml(px(6.))
                                    .pl(px(9.))
                                    .h(px(12.))
                                    .border_l_1()
                                    .border_color(rgb(THEME.colors.hover))
                                    .text_color(rgb(THEME.colors.muted))
                                    .gap(px(5.))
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
                            setting(LABELS[selected]).ml(px(10.)),
                            cx,
                            |this, index, _| this.history.zoom([5., 10., 20.][index]),
                        ))
                }
                Pane::Impulse => {
                    const LABELS: &[&str] = &["Ref zoom", "6 ms", "12 ms", "24 ms"];
                    const DURATIONS: [Option<u8>; 4] = [None, Some(6), Some(12), Some(24)];
                    let selected = DURATIONS
                        .iter()
                        .position(|&duration| duration == c.impulse_duration(tile.impulse_duration))
                        .unwrap_or(0);
                    head.when(rect.w > 260., |h| {
                        h.child(row().gap(px(7.)).ml(px(5.)).children(
                            c.visible().take(2).enumerate().map(|(i, id)| {
                                let color = trace_color(id);
                                row()
                                    .gap(px(3.))
                                    .text_color(rgb(color))
                                    .child(swatch(color, false))
                                    .child(if i == 0 { "A" } else { "B" })
                            }),
                        ))
                    })
                    .child(div().flex_1())
                    .when(rect.w > 218., |s| {
                        s.child(self.dropdown(
                            id,
                            Dropdown::new("duration", "Impulse time range", LABELS, selected),
                            setting(LABELS[selected]),
                            cx,
                            move |this, index, _| {
                                this.workspace
                                    .layout_mut()
                                    .edit_tile(id, |t| t.impulse_duration = DURATIONS[index]);
                            },
                        ))
                    })
                }
                _ => {
                    let badge = match pane {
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
                    head.child(
                        div()
                            .flex_1()
                            .text_right()
                            .pr(px(6.))
                            .text_color(rgb(THEME.chrome.status))
                            .min_w_0()
                            .truncate()
                            .child(badge),
                    )
                }
            }
        };
        head.child(self.tile_actions(tile, rect, cx))
    }
}
