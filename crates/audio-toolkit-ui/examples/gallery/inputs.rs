use super::{group, hint, section, Gallery};
use audio_toolkit_theme::THEME;
use audio_toolkit_ui::{field, switch, Dropdown, EditorStyle, InlineEditor};
use gpui::{
    div, prelude::*, px, rgb, Context, Div, Entity, FocusHandle, Focusable, KeyDownEvent, Role,
    Subscription, Window,
};

pub(super) struct Inputs {
    mode: usize,
    snap: bool,
    pub(super) name: String,
    name_focus: FocusHandle,
    editor: Option<(Entity<InlineEditor>, Subscription)>,
}

impl Inputs {
    pub(super) fn new(cx: &Context<Gallery>) -> Self {
        Self {
            mode: 0,
            snap: false,
            name: "Reference A".into(),
            name_focus: cx.focus_handle().tab_stop(true),
            editor: None,
        }
    }

    pub(super) fn editing(&self) -> bool {
        self.editor.is_some()
    }
}

impl Gallery {
    fn edit_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let style = EditorStyle::Text {
            left: 8.,
            right: 8.,
            max_width: px(156.).into(),
        };
        let editor =
            cx.new(|cx| InlineEditor::new("editor", "Name", &self.inputs.name, style, 40, cx));
        let focus = editor.focus_handle(cx);
        let blur = cx.on_blur(&focus, window, |this, window, cx| {
            this.save_name(cx);
            // When you switch apps, GPUI keeps focus on the editor we just closed.
            if !window.is_window_active() {
                window.focus(&this.inputs.name_focus, cx);
            }
        });
        self.inputs.editor = Some((editor, blur));
        window.focus(&focus, cx);
        cx.notify();
    }

    fn save_name(&mut self, cx: &mut Context<Self>) {
        if let Some((editor, _)) = self.inputs.editor.take() {
            let name = editor.read(cx).text().trim();
            if !name.is_empty() {
                self.inputs.name = name.to_owned();
            }
            cx.notify();
        }
    }

    fn editor_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((editor, _)) = &self.inputs.editor else {
            return;
        };
        if editor.read(cx).composing() {
            return;
        }
        match event.keystroke.key.as_str() {
            "escape" => self.inputs.editor = None,
            "enter" => self.save_name(cx),
            "tab" => {
                self.save_name(cx);
                // Let the gallery handle Tab while the editor still has focus.
                return;
            }
            _ => return,
        }
        window.focus(&self.inputs.name_focus, cx);
        window.prevent_default();
        cx.stop_propagation();
        cx.notify();
    }

    pub(super) fn inputs(&self, cx: &mut Context<Self>) -> Div {
        let choice = Dropdown::new(
            "mode",
            "Display",
            &["Overlay", "Stacked", "Side by side"],
            self.inputs.mode,
        );
        let dropdown = choice.render(
            choice.field_trigger(0.55),
            self.dropdown.as_ref(),
            cx,
            |this, menu| this.dropdown = menu,
            |this, index, _| this.inputs.mode = index,
        );
        let toggle = cx.listener(|this, _, _, cx| {
            this.inputs.snap = !this.inputs.snap;
            cx.notify();
        });
        let name = if let Some((editor, _)) = &self.inputs.editor {
            div()
                .flex_none()
                .on_key_down(cx.listener(Self::editor_key_down))
                .on_mouse_down_out(cx.listener(|this, _, window, cx| {
                    this.save_name(cx);
                    window.focus(&this.focus, cx);
                }))
                .child(editor.clone())
                .into_any_element()
        } else {
            div()
                .id("edit-name")
                .debug_selector(|| "edit-name".into())
                .track_focus(&self.inputs.name_focus)
                .role(Role::Button)
                .aria_label(format!("Edit name, {}", self.inputs.name))
                .max_w(px(156.))
                .truncate()
                .px(px(8.))
                .py(px(2.))
                .rounded(px(THEME.radius.control))
                .bg(rgb(THEME.colors.field))
                .cursor_text()
                .hover(|s| s.bg(rgb(THEME.colors.hover)))
                .focus_visible(|s| s.bg(rgb(THEME.colors.selected())))
                .child(self.inputs.name.clone())
                .on_click(cx.listener(|this, _, window, cx| this.edit_name(window, cx)))
                .into_any_element()
        };
        section("Inputs")
            .child(
                group()
                    .child(field("Display", dropdown))
                    .child(field(
                        "Snap to grid",
                        switch("snap", "Snap to grid", self.inputs.snap)
                            .on_change(move |_, event, window, cx| toggle(event, window, cx)),
                    ))
                    .child(field("Name", name).h(px(21.))),
            )
            .child(hint("Click the name to edit · Enter saves · Esc cancels"))
    }
}
