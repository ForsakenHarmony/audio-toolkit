use audio_toolkit_shell as shell;
use gpui::{div, prelude::*, px, Context, FocusHandle, Window};

pub(crate) struct MeasurementWorkspace {
    focus: FocusHandle,
}

impl MeasurementWorkspace {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        audio_toolkit_theme::load_fonts(cx);
        window.set_window_title("Measurement · Audio Toolkit");
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Self { focus }
    }
}

impl Render for MeasurementWorkspace {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        shell::root(div())
            .track_focus(&self.focus)
            .child(shell::title_bar(window, true, |row, _| {
                row.child("Measurement").child(shell::drag_space())
            }))
            .child(
                audio_toolkit_ui::empty_state(
                    include_bytes!("../assets/waveform.svg"),
                    "No measurements yet",
                )
                .debug_selector(|| "empty-measurement".into())
                .flex_1()
                .mx(px(3.))
                .mb(px(3.)),
            )
    }
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::*;
    use gpui::{size, TestAppContext, VisualTestContext};

    #[test]
    fn measurement_starts_empty_and_fills_the_window_below_the_title_bar() {
        let mut cx = TestAppContext::single();
        let window = cx.open_window(size(px(1100.), px(700.)), MeasurementWorkspace::new);
        let mut ui = VisualTestContext::from_window(window.into(), &cx);
        for (w, h) in [(1100., 700.), (1440., 900.)] {
            cx.simulate_window_resize(window.into(), size(px(w), px(h)));
            cx.run_until_parked();
            ui.simulate_keystrokes("c space");
            let body = ui.debug_bounds("empty-measurement").unwrap();
            assert_eq!(body.top(), px(shell::TITLE_BAR_HEIGHT));
            assert_eq!(body.bottom(), px(h - 3.));
            assert_eq!(body.size.width, px(w - 6.));
            assert!(ui.debug_bounds("layout-0").is_none());
            assert!(ui.debug_bounds("capture").is_none());
        }
    }
}
