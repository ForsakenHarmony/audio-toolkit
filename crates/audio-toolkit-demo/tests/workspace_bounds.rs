use std::{cell::RefCell, collections::HashMap, rc::Rc};

use audio_toolkit_demo::AudioToolkitApp;
use gpui::{px, size, TestAppContext};

#[test]
fn reported_workspace_bounds_follow_the_window_in_logical_pixels() {
    let mut cx = TestAppContext::single();
    let layout = Rc::new(RefCell::new(HashMap::new()));
    let observer = layout.clone();
    let window = cx.open_window(size(px(1440.), px(900.)), |window, cx| {
        AudioToolkitApp::new(window, cx).with_layout_observer(move |name, bounds| {
            observer.borrow_mut().insert(name, bounds);
        })
    });

    for (width, height) in [(1440., 900.), (1100., 700.), (1100., 640.)] {
        cx.simulate_window_resize(window.into(), size(px(width), px(height)));
        cx.run_until_parked();
        let layout = layout.borrow();
        let title = layout["titlebar"];
        let workspace = layout["workspace"];
        let footer = layout["footer"];
        assert_eq!(title.size.width, px(width));
        assert_eq!(footer.bottom(), px(height));
        assert_eq!(title.bottom(), workspace.top());
        assert_eq!(workspace.bottom(), footer.top());
        assert!(workspace.size.width > px(0.) && workspace.size.height > px(0.));
    }
}
