use crate::plots::trace_color;
use crate::{
    comparison::{format_hz, signed, Comparison, Reading, COHERENCE_LIMIT},
    AudioToolkitApp,
};
use audio_toolkit_ui::theme::THEME;
use gpui::{div, prelude::*, px, rgb, Context, Div, IntoElement};

fn row(h: f32) -> Div {
    div()
        .flex()
        .flex_none()
        .h(px(h))
        .items_center()
        .whitespace_nowrap()
}

pub(crate) fn swatch(color: u32, dashed: bool) -> Div {
    if dashed {
        row(2.)
            .gap(px(2.))
            .children((0..4).map(|_| div().size(px(2.)).bg(rgb(color))))
    } else {
        div().w(px(11.)).h(px(2.)).bg(rgb(color)).flex_none()
    }
}

fn table_row(name: Div, reading: Option<Reading>) -> Div {
    let (gain, phase) = reading
        .map(|r| (signed(r.db, 2), signed(r.phase, 1)))
        .unwrap_or_else(|| ("—".into(), "—".into()));
    let low = reading.is_some_and(Reading::low);
    row(21.)
        .px(px(6.))
        .child(name.flex_1().min_w_0().truncate())
        .when(low, |s| s.text_color(rgb(THEME.colors.muted)))
        .child(div().w(px(46.)).text_right().child(gain))
        .child(div().w(px(52.)).text_right().child(phase))
}

impl AudioToolkitApp {
    pub(crate) fn inspector(
        &self,
        width: f32,
        height: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let c = &self.comparison;
        let head = row(if height < 300. { 20. } else { 22. })
            .justify_between()
            .px(px(1.))
            .child(div().font_weight(THEME.font.bold()).child("Cursor"))
            .child(format_hz(c.cursor_hz));
        let labels = row(19.)
            .px(px(6.))
            .text_color(rgb(THEME.colors.caption))
            .border_b_1()
            .border_color(rgb(THEME.colors.border))
            .child(div().flex_1().child("Trace"))
            .child(div().w(px(46.)).text_right().child("dB"))
            .child(div().w(px(52.)).text_right().child("Phase °"));
        let mut table = div()
            .flex()
            .flex_col()
            .flex_none()
            .rounded(px(THEME.radius.table))
            .bg(rgb(THEME.colors.surface))
            .overflow_hidden()
            .child(labels)
            .child(
                div()
                    .id("readouts")
                    .overflow_y_scroll()
                    .max_h(px(((height - 257.) / 21.).floor().max(4.) * 21.))
                    .children(c.visible().enumerate().map(|(i, id)| {
                        let trace = c.trace(id);
                        let name = row(21.)
                            .gap(px(5.))
                            .child(div().w(px(8.)).text_color(rgb(THEME.colors.muted)).child(
                                match i {
                                    0 => "A",
                                    1 => "B",
                                    _ => "",
                                },
                            ))
                            .child(swatch(trace_color(id), false))
                            .child(div().truncate().child(trace.name.to_string()));
                        table_row(name, c.current(id))
                            .id(("reading", id))
                            .cursor_pointer()
                            .when(i % 2 == 0, |s| s.bg(rgb(THEME.table.alternate)))
                            .hover(|s| s.bg(rgb(THEME.colors.hover)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.edit(cx, |c| c.choose(id, i > 1))
                            }))
                    })),
            );
        if let Some(b) = c.b() {
            let diff = c
                .current(b)
                .zip(c.current(c.a()))
                .map(|(b, a)| b.difference(a));
            table = table.child(
                table_row(div().child("Δ B − A"), diff)
                    .h(px(23.))
                    .border_t_1()
                    .border_color(rgb(THEME.table.difference_border))
                    .bg(rgb(THEME.table.difference)),
            );
        }
        let key = row(19.)
            .px(px(6.))
            .gap(px(6.))
            .text_size(px(THEME.font.caption))
            .text_color(rgb(THEME.table.key));
        let key = if c.current(c.a()).is_some() {
            key.child(swatch(THEME.table.key, true))
                .child(format!("Low coherence < {:.0}%", 100. * COHERENCE_LIMIT))
        } else {
            key.child("No data above 24 kHz")
        };
        div()
            .id("inspector-body")
            .size_full()
            .overflow_y_scroll()
            .pt(px(3.))
            .px(px(7.))
            .child(head)
            .child(
                div()
                    .text_size(px(THEME.font.compact))
                    .child(table)
                    .child(key)
                    .child(details(c, width)),
            )
    }
}

fn details(c: &Comparison, width: f32) -> Div {
    let ids = std::iter::once(c.a()).chain(c.b());
    let pad = if width <= 235. { 3. } else { 6. };
    let label = |text: &'static str| {
        div()
            .w(gpui::relative(0.37))
            .px(px(pad))
            .text_color(rgb(THEME.table.label))
            .child(text)
    };
    let header = row(21.)
        .font_weight(THEME.font.bold())
        .border_b_1()
        .border_color(rgb(THEME.table.separator))
        .child(label("Details"))
        .children(ids.clone().enumerate().map(|(i, id)| {
            let color = trace_color(id);
            row(20.)
                .flex_1()
                .justify_end()
                .px(px(pad))
                .text_color(rgb(color))
                .gap(px(5.))
                .child(swatch(color, false))
                .child(if i == 0 { "A" } else { "B" })
        }));
    let fields = [
        "Coherence",
        "Capture",
        "Arrival",
        "Ref delay",
        "In / Ref",
        "Rate",
    ];
    div()
        .mt(px(3.))
        .rounded(px(THEME.radius.table))
        .bg(rgb(THEME.colors.surface))
        .overflow_hidden()
        .child(header)
        .children(fields.into_iter().enumerate().map(|(i, field)| {
            let values = ids
                .clone()
                .map(|id| {
                    let t = c.trace(id);
                    match i {
                        0 => c
                            .current(id)
                            .map(|r| format!("{:.1}%", r.coherence * 100.))
                            .unwrap_or_else(|| "—".into()),
                        1 => t.source.to_string(),
                        2 => format!("{:.2} ms", t.arrival),
                        3 => format!("{:.2} ms", t.delay),
                        4 => format!("{} / 4", t.input),
                        _ => "48 kHz".to_string(),
                    }
                })
                .collect::<Vec<_>>();
            let shared = i >= 4 && values.len() == 2 && values[0] == values[1];
            let line = row(19.)
                .when(i % 2 == 0, |s| s.bg(rgb(THEME.table.alternate)))
                .child(label(field));
            if shared {
                line.child(
                    div()
                        .flex_1()
                        .text_center()
                        .text_color(rgb(THEME.colors.value))
                        .child(values[0].clone()),
                )
            } else {
                line.children(
                    values
                        .into_iter()
                        .map(|value| div().flex_1().px(px(pad)).text_right().child(value)),
                )
            }
        }))
}
