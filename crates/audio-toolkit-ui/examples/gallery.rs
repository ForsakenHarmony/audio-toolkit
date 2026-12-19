//! Run with cargo run -p audio-toolkit-ui --example gallery.
use audio_toolkit_shell as shell;
use audio_toolkit_ui::{
    button, caption_row, field, slider_field, Dropdown, Form, Logarithmic, OpenDropdown, Slider,
    SliderDrag,
};
use gpui::{div, prelude::*, px, Context, FocusHandle, KeyDownEvent, Window};

fn main() {
    gpui_platform::application()
        .with_quit_mode(gpui::QuitMode::LastWindowClosed)
        .run(|cx| shell::open_main_window(cx, Gallery::new));
}

struct Gallery {
    focus: FocusHandle,
    layout: usize,
    menu: Option<OpenDropdown>,
    value: f32,
    drag: Option<SliderDrag<Logarithmic>>,
}

impl Gallery {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        audio_toolkit_theme::load_fonts(cx);
        window.set_window_title("Component gallery · Audio Toolkit");
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        cx.observe_window_bounds(window, |this, _, cx| {
            if this.menu.take().is_some() {
                cx.notify();
            }
        })
        .detach();
        Self {
            focus,
            layout: 0,
            menu: None,
            value: 10.,
            drag: None,
        }
    }

    fn set_value(&mut self, value: f32) {
        self.value = value;
    }
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let form = Form::new(self.layout == 1);
        let choice = Dropdown::new(
            "layout",
            "Spacing",
            &[
                "Standard",
                "Compact",
                "Standard with a long label to check truncation",
            ],
            self.layout,
        );
        let dropdown = choice.render(
            choice.field_trigger(0.55),
            self.menu,
            cx,
            |this, menu| this.menu = menu,
            |this, i, _| this.layout = i,
        );
        let slider = Slider::new("zoom", "Zoom", self.value, Logarithmic::new(1., 100.), 1.)
            .render(cx, |this, drag| this.drag = Some(drag), Self::set_value);
        let controls = div()
            .flex()
            .flex_col()
            .w(px(320.))
            .child(form.heading("Fields"))
            .child(
                form.group()
                    .gap(px(form.gap))
                    .child(field("Spacing", dropdown))
                    .child(slider_field("Zoom", slider, format!("{}×", self.value)))
                    .child(caption_row().child("Logarithmic").child("1× to 100×")),
            )
            .child(form.heading("Actions"))
            .child(
                form.group()
                    .gap(px(form.gap))
                    .child(field(
                        "Restore defaults",
                        button("reset", "Reset").w(px(61.)).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.layout = 0;
                                this.value = 10.;
                                cx.notify();
                            },
                        )),
                    ))
                    .child(field(
                        "Unavailable",
                        button("disabled", "Apply").w(px(61.)).disabled(true),
                    )),
            );
        let root = shell::root(div())
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "tab" if event.keystroke.modifiers.shift => window.focus_prev(cx),
                    "tab" => window.focus_next(cx),
                    "escape" => {
                        if let Some(drag) = this.drag.take() {
                            this.set_value(drag.original());
                            cx.notify();
                        }
                    }
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .child(shell::title_bar(window, true, |bar, _| {
                bar.child("Component gallery").child(shell::drag_space())
            }))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .justify_center()
                    .items_center()
                    .child(controls),
            );
        root.when_some(self.drag, |root, drag| {
            drag.track(root, cx, Self::set_value, |this| this.drag = None)
        })
    }
}
