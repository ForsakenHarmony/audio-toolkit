use super::{
    body, button, leader, row,
    transport::{MAX_LEVEL, MIN_LEVEL},
    Drag, Spacing,
};
use crate::AudioToolkitApp;
use audio_toolkit_ui::theme::THEME;
use gpui::{
    div, prelude::*, px, relative, rgb, Bounds, Context, KeyDownEvent, MouseButton, MouseDownEvent,
    Pixels, Role, Window,
};

impl AudioToolkitApp {
    pub(crate) fn live(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let spacing = Spacing::for_window(window);
        let t = &self.transport;
        let on = t.generated;
        let toggle = cx.listener(|this, _, _, cx| {
            this.transport.toggle_generator();
            cx.notify();
        });
        let noise = audio_toolkit_ui::switch("noise", "Pink noise · OUT 1", on)
            .on_change(move |_, event, window, cx| toggle(event, window, cx));
        body().child(
            spacing
                .group()
                .gap(px(spacing.gap))
                .child(
                    row().child("All views").child(leader()).child(
                        button("pause", if t.paused { "Resume" } else { "Pause" })
                            .disabled(!on)
                            .aria_keyshortcuts("Space")
                            .w(px(61.))
                            .on_click(|_, window, cx| {
                                window.dispatch_action(Box::new(crate::chrome::TogglePause), cx)
                            }),
                    ),
                )
                .child(
                    row()
                        .child("Pink noise · OUT 1")
                        .child(leader())
                        .child(noise),
                )
                .child(
                    row().child("Level").child(self.level_slider(cx)).child(
                        div()
                            .w(px(61.))
                            .text_right()
                            .text_size(px(THEME.font.caption))
                            .child(format!("{} dBFS", t.level)),
                    ),
                )
                .child(
                    row()
                        .h(px(15.))
                        .justify_between()
                        .text_color(rgb(THEME.colors.caption))
                        .text_size(px(THEME.font.caption))
                        .child(if t.fade < 1. {
                            format!("Fade in · {:.0}%", t.fade * 100.)
                        } else {
                            "Fade in · 1 s".into()
                        })
                        .child("Max −6 dBFS"),
                ),
        )
    }

    fn level_slider(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let value = self.transport.level;
        let fraction = (value - MIN_LEVEL) as f32 / (MAX_LEVEL - MIN_LEVEL) as f32;
        let (bounds, probe) = super::control_bounds();
        div()
            .id("output")
            .debug_selector(|| "output".into())
            .role(Role::Slider)
            .aria_label("Generator level · dBFS")
            .aria_min_numeric_value(MIN_LEVEL.into())
            .aria_max_numeric_value(MAX_LEVEL.into())
            .aria_numeric_value(value.into())
            .aria_numeric_value_step(1.)
            .flex()
            .items_center()
            .flex_1()
            .h_full()
            .focusable()
            .tab_stop(true)
            .focus_visible(|s| s.bg(rgb(THEME.colors.selected())))
            .cursor_pointer()
            .group("output")
            .child(probe)
            .child(
                div()
                    .flex_1()
                    .h(px(4.))
                    .pr(px(9.))
                    .bg(rgb(THEME.controls.slider_track))
                    .child(
                        div()
                            .relative()
                            .left(relative(fraction))
                            .top(px(-4.))
                            .w(px(9.))
                            .h(px(12.))
                            .rounded(px(THEME.radius.small))
                            .bg(rgb(THEME.controls.slider_thumb))
                            .group_hover("output", |s| s.bg(rgb(THEME.colors.accent))),
                    ),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    this.drag = Some(Drag::Level {
                        bounds: bounds.get(),
                        original: value,
                    });
                    this.adjust_level(event.position.x, bounds.get(), cx);
                }),
            )
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                let level = match event.keystroke.key.as_str() {
                    "left" | "down" => value - 1,
                    "right" | "up" => value + 1,
                    "home" => MIN_LEVEL,
                    "end" => MAX_LEVEL,
                    "escape" | "tab" => return,
                    _ => {
                        cx.stop_propagation();
                        return;
                    }
                };
                this.transport.set_level(level);
                window.prevent_default();
                cx.stop_propagation();
                cx.notify();
            }))
    }

    pub(super) fn adjust_level(
        &mut self,
        x: Pixels,
        bounds: Bounds<Pixels>,
        cx: &mut Context<Self>,
    ) {
        // Keep the 9 px thumb inside the track at both endpoints.
        let t = ((x - bounds.left() - px(4.5)) / (bounds.size.width - px(9.)).max(px(1.)))
            .clamp(0., 1.);
        self.transport
            .set_level(MIN_LEVEL + (t * (MAX_LEVEL - MIN_LEVEL) as f32).round() as i32);
        cx.notify();
    }
}
