//! Run with cargo run -p audio-toolkit-ui --example gallery.
mod buttons;
mod forms;
mod inputs;
mod menus;
mod meters;
mod navigation;
mod sliders;
mod theme;

#[cfg(all(test, debug_assertions))]
mod tests;

use audio_toolkit_shell as shell;
use audio_toolkit_theme::THEME;
use audio_toolkit_ui::{caption_row, empty_state, row, Form, OpenDropdown, PopupMenu};
use gpui::{div, prelude::*, px, rgb, Context, Div, Entity, FocusHandle, KeyDownEvent, Window};

fn main() {
    gpui_platform::application()
        .with_quit_mode(gpui::QuitMode::LastWindowClosed)
        .run(|cx| shell::open_main_window(cx, vec![], Gallery::new));
}

struct Gallery {
    focus: FocusHandle,
    count: usize,
    meters: meters::Example,
    dropdown: Option<OpenDropdown>,
    inputs: inputs::Inputs,
    sliders: sliders::Sliders,
    source: usize,
    labels: bool,
    tab: usize,
    menu_focus: FocusHandle,
    menu: Option<(gpui::Point<gpui::Pixels>, Entity<PopupMenu<&'static str>>)>,
    sort: &'static str,
}

impl Gallery {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        audio_toolkit_theme::load_fonts(cx);
        window.set_window_title("Component gallery · Audio Toolkit");
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        shell::observe_window_resize(window, cx, |this, window, cx| {
            if this.menu.take().is_some() {
                window.focus(&this.menu_focus, cx);
            }
            this.dropdown = None;
            cx.notify();
        })
        .detach();
        Self {
            focus,
            count: 0,
            meters: meters::Example::new(cx),
            dropdown: None,
            inputs: inputs::Inputs::new(cx),
            sliders: sliders::Sliders::default(),
            source: 0,
            labels: true,
            tab: 0,
            menu_focus: cx.focus_handle().tab_stop(true),
            menu: None,
            sort: "Name",
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.inputs.editing() {
            return;
        }
        match event.keystroke.key.as_str() {
            "r" if !event.keystroke.modifiers.modified() => self.count = 0,
            "escape" => self.sliders.cancel(),
            "tab" if event.keystroke.modifiers.shift => window.focus_prev(cx),
            "tab" => window.focus_next(cx),
            _ => return,
        }
        window.prevent_default();
        cx.stop_propagation();
        cx.notify();
    }
}

fn column(gap: f32) -> Div {
    div().flex().flex_col().gap(px(gap))
}

fn section(name: &'static str) -> Div {
    column(8.).flex_1().min_w_0().child(
        row()
            .gap(px(10.))
            .font_weight(THEME.font.bold)
            .text_size(px(THEME.font.title))
            .child(name)
            .child(div().flex_1().h(px(1.)).bg(rgb(THEME.colors.border))),
    )
}

fn group() -> Div {
    Form::new(false).group().gap(px(6.)).py(px(6.))
}

fn hint(text: &'static str) -> Div {
    caption_row().child(text)
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let band = || div().flex().gap(px(28.));
        let compact = window.viewport_size().height <= px(Form::COMPACT_HEIGHT);
        let content = column(if compact { 9. } else { 24. })
            .w_full()
            .max_w(px(1176.))
            .px(px(24.))
            .py(px(if compact { 4. } else { 24. }))
            .whitespace_nowrap()
            .child(
                band()
                    .child(self.buttons(cx))
                    .child(self.navigation(cx))
                    .child(section("Empty state").child(
                        empty_state(include_bytes!("waveform.svg"), "No traces selected").flex_1(),
                    )),
            )
            .child(
                band()
                    .child(self.inputs(cx))
                    .child(self.menus(cx))
                    .child(theme::typography()),
            )
            .child(
                band()
                    .child(self.sliders(cx))
                    .child(self.forms(cx))
                    .child(theme::colors()),
            )
            .child(self.levels(cx));
        let root = shell::root(div())
            .track_focus(&self.focus)
            // Holding Enter or Space can reopen the menu or editor we just closed.
            .when(!self.inputs.editing(), |root| {
                root.capture_key_down(|event, window, cx| {
                    if event.is_held && matches!(event.keystroke.key.as_str(), "enter" | "space") {
                        window.prevent_default();
                        cx.stop_propagation();
                    }
                })
            })
            .on_key_down(cx.listener(Self::key_down))
            .child(shell::title_bar(window, true, |bar, _| {
                bar.child("Component gallery").child(shell::drag_space())
            }))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .justify_center()
                    .items_center()
                    .child(content),
            )
            .when_some(self.menu.clone(), |root, (position, menu)| {
                root.child(audio_toolkit_ui::popup_at(position, menu))
            });
        self.sliders.track(root, cx)
    }
}
