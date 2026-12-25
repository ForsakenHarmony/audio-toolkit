use crate::{button, menu_surface, row, scrollable_fields};
use audio_toolkit_theme::{root_style, ui, THEME};
use gpui::{
    div, prelude::*, rgba, App, Context, EventEmitter, FocusHandle, Focusable, PromptButton,
    PromptResponse, SharedString, Window,
};

/// Provide keyboard support for simple alerts and cancel-first confirmations.
pub fn install_alerts(cx: &mut App) {
    cx.set_prompt_builder(|level, message, detail, actions, handle, window, cx| {
        if !matches!(
            actions,
            [PromptButton::Ok(_)] | [PromptButton::Cancel(_), _]
        ) {
            return gpui::fallback_prompt_renderer(
                level, message, detail, actions, handle, window, cx,
            );
        }
        let alert = cx.new(|cx| Alert {
            focus: cx.focus_handle(),
            dismiss: actions[0].label().clone(),
            confirm: actions
                .get(1)
                .map(|action| (action.label().clone(), cx.focus_handle())),
            message: message.to_owned(),
            detail: detail.map(str::to_owned),
        });
        handle.with_view(alert, window, cx)
    });
}

struct Alert {
    focus: FocusHandle,
    dismiss: SharedString,
    confirm: Option<(SharedString, FocusHandle)>,
    message: String,
    detail: Option<String>,
}

impl Focusable for Alert {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl EventEmitter<PromptResponse> for Alert {}

impl Render for Alert {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dialog = menu_surface()
            .id("alert")
            .role(gpui::Role::Dialog)
            .aria_label(self.message.clone())
            .w(ui(334.))
            .p(ui(10.))
            .gap(ui(8.))
            .whitespace_normal()
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "escape" => cx.emit(PromptResponse(0)),
                    "tab" => {
                        if let Some((_, confirm)) = &this.confirm {
                            let next = if this.focus.is_focused(window) {
                                confirm
                            } else {
                                &this.focus
                            };
                            window.focus(next, cx);
                        }
                    }
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .child(
                div()
                    .font_weight(THEME.font.bold)
                    .child(self.message.clone()),
            )
            .children(self.detail.clone().map(|text| {
                scrollable_fields(div().id("alert-details").max_h(ui(200.)).child(text))
            }))
            .child(
                row()
                    .justify_end()
                    .child(
                        button("alert-dismiss", self.dismiss.clone())
                            .track_focus(&self.focus)
                            .min_w(ui(64.))
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(PromptResponse(0)))),
                    )
                    .children(self.confirm.as_ref().map(|(label, focus)| {
                        button("alert-confirm", label.clone())
                            .track_focus(focus)
                            .min_w(ui(64.))
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(PromptResponse(1))))
                    })),
            );
        root_style(div())
            .size_full()
            .occlude()
            .bg(rgba(0x00000066))
            .flex()
            .items_center()
            .justify_center()
            .child(dialog)
    }
}
