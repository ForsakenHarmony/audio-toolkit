//! Interaction tests use debug builds because GPUI omits selector bounds in release.
use crate::AudioToolkitApp;
use gpui::{px, size, TestAppContext, VisualTestContext};

pub fn setup() -> (
    TestAppContext,
    gpui::WindowHandle<AudioToolkitApp>,
    VisualTestContext,
) {
    let mut cx = TestAppContext::single();
    let window = cx.open_window(size(px(1100.), px(700.)), AudioToolkitApp::new);
    let ui = VisualTestContext::from_window(window.into(), &cx);
    (cx, window, ui)
}

pub fn click(ui: &mut VisualTestContext, selector: &'static str) {
    let point = ui
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("missing {selector}"))
        .center();
    ui.simulate_click(point, Default::default());
}
