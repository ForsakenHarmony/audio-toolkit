use crate::button;
use audio_toolkit_theme::{ui, THEME};
use gpui::{div, prelude::*, rgb, ClickEvent, Context, Div, MouseButton, Window};

#[derive(gpui::Action, Clone, PartialEq)]
#[action(no_json, no_register)]
pub(super) struct EditField;

/// Show the saved value until the user activates the inline editor.
pub fn text_field<V: 'static>(
    id: &'static str,
    label: &'static str,
    value: String,
    disabled: bool,
    cx: &Context<V>,
    edit: impl Fn(&mut V, &mut Window, &mut Context<V>) + Copy + 'static,
) -> Div {
    let trigger = button(id, "")
        .accessibility_label(format!("{label} {value}"))
        .disabled(disabled)
        .w_full()
        .h_auto()
        .min_h(ui(crate::CONTROL_HEIGHT))
        .px(ui(4.))
        .justify_start()
        .bg(rgb(THEME.colors.field))
        .cursor_text()
        .child(div().min_w_0().whitespace_normal().child(value))
        .on_click(cx.listener(move |view, event: &ClickEvent, window, cx| {
            if !matches!(event, ClickEvent::Mouse(_)) {
                edit(view, window, cx);
            }
        }));
    // Committing the previous field can move this row before mouse-up.
    div().child(trigger).when(!disabled, |field| {
        field
            .on_action(cx.listener(move |view, _: &EditField, window, cx| edit(view, window, cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |view, _, window, cx| edit(view, window, cx)),
            )
    })
}
