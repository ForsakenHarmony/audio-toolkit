use crate::{comparison::Comparison, AudioToolkitApp};
use audio_toolkit_ui::theme::THEME;
use gpui::{
    anchored, deferred, div, prelude::*, px, rgb, Context, FocusHandle, IntoElement, KeyDownEvent,
    MouseButton, Pixels, Point, Window,
};

type Action = (&'static str, fn(&mut Comparison, usize));

pub(crate) struct TraceMenu {
    id: usize,
    position: Point<Pixels>,
    focus: FocusHandle,
    actions: Vec<Action>,
    index: usize,
}

impl TraceMenu {
    pub fn new(id: usize, position: Point<Pixels>, focus: FocusHandle, data: &Comparison) -> Self {
        let visible = data.visible().any(|i| i == id);
        let mut actions: Vec<Action> = vec![("Set as A", |c, id| c.choose(id, false))];
        if id != data.a() || data.b().is_some() {
            actions.push(("Set as B", |c, id| c.choose(id, true)));
        }
        actions.push(("Solo trace", |c, id| {
            c.choose(id, false);
            c.solo();
        }));
        if !visible || data.b().is_some() {
            actions.push((
                if visible { "Hide trace" } else { "Show trace" },
                Comparison::toggle,
            ));
        }
        Self {
            id,
            position,
            focus,
            actions,
            index: 0,
        }
    }

    pub fn render(&self, cx: &mut Context<AudioToolkitApp>) -> impl IntoElement {
        let list = div()
            .id("trace-menu")
            .role(gpui::Role::Menu)
            .aria_label("Trace actions")
            .flex()
            .flex_col()
            .w(px(144.))
            .p(px(3.))
            .rounded(px(THEME.radius.menu))
            .bg(rgb(THEME.colors.surface))
            .border_1()
            .border_color(rgb(THEME.colors.hover))
            .shadow_lg()
            .occlude()
            .track_focus(&self.focus)
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.tree.menu = None;
                cx.notify();
            }))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let Some(menu) = this.tree.menu.as_mut() else {
                    return;
                };
                let last = menu.actions.len() - 1;
                match event.keystroke.key.as_str() {
                    "up" => menu.index = menu.index.checked_sub(1).unwrap_or(last),
                    "down" => menu.index = (menu.index + 1) % (last + 1),
                    "home" => menu.index = 0,
                    "end" => menu.index = last,
                    "escape" | "tab" => this.finish_trace_menu(None, window, cx),
                    "enter" | "space" => {
                        let index = menu.index;
                        this.finish_trace_menu(Some(index), window, cx)
                    }
                    _ => {}
                }
                cx.notify();
                cx.stop_propagation();
            }))
            .children(self.actions.iter().enumerate().map(|(index, &(label, _))| {
                div()
                    .id(label)
                    .role(gpui::Role::MenuItem)
                    .aria_label(label)
                    .when(index == self.index, |s| s.aria_active_descendant())
                    .debug_selector(move || label.into())
                    .flex()
                    .items_center()
                    .px(px(7.))
                    .h(px(22.))
                    .rounded(px(THEME.radius.control))
                    .when(index == self.index, |s| s.bg(rgb(THEME.colors.selected())))
                    .hover(|s| s.bg(rgb(THEME.colors.hover)))
                    .cursor_pointer()
                    .child(label)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.finish_trace_menu(Some(index), window, cx);
                    }))
            }));
        deferred(
            anchored()
                .position(self.position)
                .snap_to_window_with_margin(px(3.))
                .child(list),
        )
    }
}

impl AudioToolkitApp {
    fn finish_trace_menu(
        &mut self,
        choice: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(menu) = self.tree.menu.take() {
            if let Some(index) = choice {
                let (_, run) = menu.actions[index];
                self.edit(cx, |c| run(c, menu.id));
            }
            window.focus(&self.focus_handle, cx);
            cx.notify();
        }
    }
}
