use crate::{
    comparison::frequency_at,
    layout::{Pane, Rect},
    metrics::*,
    plots, AudioToolkitApp,
};
use audio_toolkit_ui::theme::THEME;
use gpui::{
    anchored, deferred, div, point, prelude::*, px, rgb, Context, Div, MouseButton, MouseDownEvent,
    MouseMoveEvent, Window,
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
        pane: Pane,
        rect: Rect,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let active = pane == self.workspace.layout().focused;
        let mut frame = div()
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
                    this.workspace.layout_mut().focused = pane;
                    cx.notify()
                }),
            )
            .on_drop(cx.listener(move |this, from: &Pane, _, cx| this.swap(*from, pane, cx)));
        frame = match pane {
            Pane::Magnitude | Pane::Phase | Pane::Rta => {
                let graph = match pane {
                    Pane::Magnitude => {
                        plots::magnitude_plot(self.comparison.clone()).into_any_element()
                    }
                    Pane::Phase => plots::phase_plot(self.comparison.clone()).into_any_element(),
                    _ => plots::rta_plot(self.comparison.clone(), &self.history, self.banding)
                        .into_any_element(),
                };
                frame.child(self.cursor_surface(rect, cx).size_full().child(graph))
            }
            Pane::Impulse => frame.child(plots::impulse_plot(&self.comparison, rect.w)),
            Pane::Transfer => frame.pt(px(HEADER)).child(self.transfer(window, cx)),
            Pane::Live => frame.pt(px(HEADER)).child(self.live(window, cx)),
            Pane::Project => frame.pt(px(HEADER)).child(self.project(rect.w <= 224., cx)),
            Pane::Inspector => frame
                .pt(px(HEADER))
                .child(self.inspector(rect.w, rect.h, cx)),
            Pane::History => frame.child(self.history_view(rect, cx)),
        };
        frame
            .child(self.header(pane, rect, cx))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(THEME.radius.panel))
                    .border_1()
                    .border_color(rgb(if active {
                        THEME.colors.focus()
                    } else {
                        THEME.colors.border
                    }))
                    .drag_over::<Pane>(|s, _, _, _| s.border_color(rgb(THEME.colors.accent))),
            )
            .when(self.picker == Some(pane), |s| {
                s.child(self.picker_menu(pane, rect, cx))
            })
    }

    fn picker_menu(&self, pane: Pane, rect: Rect, cx: &mut Context<Self>) -> impl IntoElement {
        let list = div()
            .flex()
            .flex_col()
            .p(px(3.))
            .w(px(150.))
            .rounded(px(THEME.radius.menu))
            .shadow_lg()
            .bg(rgb(THEME.colors.surface))
            .border_1()
            .border_color(rgb(THEME.colors.hover))
            .occlude()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.picker = None;
                cx.notify()
            }))
            .children(Pane::ALL.map(|target| {
                div()
                    .id(("pick", target as usize))
                    .debug_selector(move || format!("pick-{}", target.key()))
                    .px(px(6.))
                    .h(px(22.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .rounded(px(THEME.radius.small))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(THEME.colors.hover)))
                    .when(target == pane, |s| s.bg(rgb(THEME.colors.selected())))
                    .child(target.name())
                    .when(
                        target != pane && self.workspace.layout().contains(target),
                        |s| s.child(div().text_color(rgb(THEME.colors.muted)).child("↔")),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.picker = None;
                        this.swap(target, pane, cx);
                    }))
            }));
        let anchor = point(
            px(GUTTER + rect.x + 19.),
            px(TITLE_BAR_HEIGHT + rect.y + HEADER),
        );
        deferred(anchored().position(anchor).snap_to_window().child(list))
    }
}

impl Render for Pane {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(8.))
            .py(px(4.))
            .rounded(px(THEME.radius.control))
            .bg(rgb(THEME.colors.surface))
            .text_color(rgb(THEME.colors.text))
            .child(self.name())
    }
}
