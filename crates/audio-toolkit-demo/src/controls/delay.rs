use super::{button, row, Drag};
use crate::{layout::TileId, AudioToolkitApp};
use audio_toolkit_theme::{ui, THEME};
use audio_toolkit_ui::{EditorStyle, InlineEditor};
use gpui::{
    div, prelude::*, rgb, Context, CursorStyle, Div, Entity, Focusable, KeyDownEvent, MouseButton,
    MouseDownEvent, Role, Subscription, Window,
};

pub(crate) struct DelayEdit {
    input: Entity<InlineEditor>,
    _blur: Subscription,
}

impl AudioToolkitApp {
    pub(super) fn begin_delay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = format!("{:.2}", self.comparison.trace(0).delay);
        let input = cx.new(|cx| {
            InlineEditor::new(
                "delay-editor",
                "Reference delay · ms",
                &text,
                EditorStyle::Number,
                40,
                cx,
            )
        });
        let focus = input.read(cx).focus_handle(cx);
        let blur = cx.on_blur(&focus, window, |this, _, cx| this.finish_delay(false, cx));
        self.delay_edit = Some(DelayEdit { input, _blur: blur });
        window.focus(&focus, cx);
        cx.notify();
    }

    fn finish_delay(&mut self, cancel: bool, cx: &mut Context<Self>) {
        let Some(edit) = self.delay_edit.take() else {
            return;
        };
        if !cancel {
            if let Ok(value) = edit.input.read(cx).text().trim().replace(',', ".").parse() {
                self.edit(cx, |c| c.set_delay(value));
            }
        }
        cx.notify();
    }

    pub(super) fn step_delay(&mut self, steps: i32, cx: &mut Context<Self>) {
        self.edit(cx, |c| c.set_delay(c.trace(0).delay + steps as f32 / 100.));
    }

    fn delay_field(&self, tile: TileId, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(edit) = &self.delay_edit else {
            return self.delay_part(tile, 0, cx).into_any_element();
        };
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .on_mouse_down_out(cx.listener(|this, _, window, cx| {
                this.finish_delay(false, cx);
                window.focus(&this.focus_handle, cx);
            }))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let key = event.keystroke.key.as_str();
                if matches!(key, "enter" | "escape" | "tab" | "up" | "down")
                    && this
                        .delay_edit
                        .as_ref()
                        .is_some_and(|e| !e.input.read(cx).composing())
                {
                    this.finish_delay(key == "escape", cx);
                    if matches!(key, "up" | "down") {
                        this.step_delay(if key == "up" { 1 } else { -1 }, cx);
                        this.begin_delay(window, cx);
                    } else if key == "tab" {
                        audio_toolkit_ui::tab_focus(event.keystroke.modifiers.shift, window, cx);
                    } else {
                        window.focus(&this.focus_handle, cx);
                    }
                    cx.stop_propagation();
                }
            }))
            .child(edit.input.clone())
            .into_any_element()
    }

    fn delay_part(&self, tile: TileId, step: i32, cx: &mut Context<Self>) -> impl IntoElement {
        let (id, label) = match step {
            -1 => ("less", "Decrease reference delay"),
            1 => ("more", "Increase reference delay"),
            _ => ("delay", "Reference delay · ms"),
        };
        let value = self.comparison.trace(0).delay;
        row()
            .id(id)
            .debug_selector(move || id.into())
            .aria_label(label)
            .focusable()
            .tab_stop(true)
            .focus_visible(|s| {
                s.bg(rgb(THEME.colors.selected()))
                    .text_color(rgb(THEME.colors.accent))
            })
            .justify_center()
            .when(step == 0, |s| {
                s.flex_1()
                    .min_w_0()
                    .role(Role::SpinButton)
                    .aria_description("Drag sideways to adjust · Click to type")
                    .aria_min_numeric_value(0.)
                    .aria_max_numeric_value(25.)
                    .aria_numeric_value(value.into())
                    .aria_numeric_value_step(0.01)
                    .cursor(CursorStyle::ResizeLeftRight)
                    .text_color(rgb(THEME.colors.bright))
                    .child(format!("{value:.2}"))
            })
            .when(step != 0, |s| {
                s.w(ui(22.))
                    .role(Role::Button)
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(THEME.colors.button_hover)))
                    .child(if step < 0 { "−" } else { "+" })
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    this.workspace.tiling_mut().focus(tile);
                    this.drag = Some(Drag::Delay {
                        start: event.position.x,
                        original: this.comparison.trace(0).delay,
                        step,
                        moved: false,
                    });
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "enter" | "space" if step == 0 => {
                        this.workspace.tiling_mut().focus(tile);
                        this.begin_delay(window, cx)
                    }
                    "enter" | "space" => this.step_delay(step, cx),
                    "up" => this.step_delay(1, cx),
                    "down" => this.step_delay(-1, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
    }

    pub(super) fn delay(&self, tile: TileId, narrow: bool, cx: &mut Context<Self>) -> Div {
        let active = self.workspace.layout().focused() == Some(tile)
            && (self.delay_edit.is_some()
                || matches!(self.drag, Some(Drag::Delay { moved: true, .. })));
        row()
            .gap(ui(5.))
            .child(
                row()
                    .gap_0()
                    .flex_1()
                    .rounded(ui(THEME.radius.control))
                    .bg(rgb(THEME.colors.field))
                    .hover(|s| s.bg(rgb(THEME.colors.hover)))
                    .child(self.delay_part(tile, -1, cx))
                    .child(if active {
                        self.delay_field(tile, cx).into_any_element()
                    } else {
                        self.delay_part(tile, 0, cx).into_any_element()
                    })
                    .child(self.delay_part(tile, 1, cx))
                    .when(active, |s| {
                        s.child(
                            div()
                                .absolute()
                                .inset_0()
                                .rounded(ui(THEME.radius.control))
                                .border_1()
                                .border_color(rgb(THEME.colors.accent)),
                        )
                    }),
            )
            .child(
                button("align", if narrow { "Align" } else { "Find & align" })
                    .accessibility_label("Find & align")
                    .w(ui(if narrow { 38. } else { 73. }))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.edit(cx, |c| c.set_delay(c.trace(0).arrival))
                    })),
            )
    }
}
