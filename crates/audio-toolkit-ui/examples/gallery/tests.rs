use super::*;
use gpui::{size, TestAppContext, VisualTestContext, WindowHandle};

fn setup() -> (TestAppContext, WindowHandle<Gallery>, VisualTestContext) {
    let mut cx = TestAppContext::single();
    let window = cx.open_window(size(px(1000.), px(610.)), Gallery::new);
    let ui = VisualTestContext::from_window(window.into(), &cx);
    (cx, window, ui)
}

fn click(ui: &mut VisualTestContext, selector: &'static str) {
    let center = ui
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("missing {selector}"))
        .center();
    ui.simulate_click(center, Default::default());
}

#[test]
fn keyboard_selection_stays_with_the_active_control() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "tab-1");
    ui.simulate_keystrokes("right");
    assert_eq!(cx.read(|cx| window.read(cx).unwrap().tab), 2);
    ui.simulate_keystrokes("1");
    assert_eq!(cx.read(|cx| window.read(cx).unwrap().tab), 0);
    click(&mut ui, "sort");
    ui.simulate_keystrokes("end enter");
    assert_eq!(cx.read(|cx| window.read(cx).unwrap().sort), "Manual order");
    ui.simulate_keystrokes("down");
    assert!(ui.debug_bounds("Manual order").is_some());
    ui.simulate_keystrokes("escape");
    assert!(ui.debug_bounds("Manual order").is_none());
    click(&mut ui, "standard-source");
    ui.simulate_keystrokes("down enter");
    assert_eq!(cx.read(|cx| window.read(cx).unwrap().source), 1);
    click(&mut ui, "compact-labels");
    assert!(!cx.read(|cx| window.read(cx).unwrap().labels));
}

#[test]
fn typing_in_the_editor_does_not_run_the_reset_shortcut() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "increment");
    click(&mut ui, "edit-name");
    ui.simulate_keystrokes("r escape");
    assert_eq!(cx.read(|cx| window.read(cx).unwrap().count), 1);
    ui.simulate_keystrokes("r");
    assert_eq!(cx.read(|cx| window.read(cx).unwrap().count), 0);
}

#[test]
fn tab_saves_the_inline_edit_and_moves_to_the_menu() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "edit-name");
    assert!(ui.debug_bounds("editor").is_some());
    ui.simulate_keystrokes("end backspace");
    ui.simulate_keystrokes("tab");
    assert!(ui.debug_bounds("editor").is_none());
    ui.simulate_keystrokes("down");
    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().inputs.name.clone()),
        "Reference"
    );
    assert!(ui.debug_bounds("Manual order").is_some());
    ui.simulate_resize(size(px(1440.), px(900.)));
    cx.run_until_parked();
    assert!(ui.debug_bounds("Manual order").is_none());
}

#[test]
fn escape_restores_each_drag_without_changing_the_other_slider() {
    let (cx, window, mut ui) = setup();
    let values = || {
        cx.read(|cx| {
            let sliders = &window.read(cx).unwrap().sliders;
            (sliders.blend, sliders.zoom)
        })
    };
    let original = values();
    for id in ["blend", "zoom"] {
        let bounds = ui.debug_bounds(id).unwrap();
        let point = gpui::point(bounds.left() + px(2.), bounds.center().y);
        ui.simulate_mouse_down(point, gpui::MouseButton::Left, Default::default());
        assert_ne!(values(), original);
        ui.simulate_keystrokes("escape");
        ui.simulate_mouse_up(point, gpui::MouseButton::Left, Default::default());
        assert_eq!(values(), original);
    }
}

#[test]
fn clicking_another_control_commits_the_edit() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "edit-name");
    ui.simulate_keystrokes("n e w");
    click(&mut ui, "mode");
    assert!(ui.debug_bounds("mode-option-1").is_some());
    ui.simulate_keystrokes("down enter");
    assert!(ui.debug_bounds("mode-option-1").is_none());
    assert!(ui.debug_bounds("editor").is_none());
    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().inputs.name.clone()),
        "new"
    );
}

#[test]
fn switching_windows_commits_the_name_and_keeps_keyboard_navigation() {
    let (cx, window, mut ui) = setup();
    ui.update(|window, _| window.activate_window());
    cx.run_until_parked();
    click(&mut ui, "increment");
    click(&mut ui, "edit-name");
    ui.simulate_keystrokes("x");
    ui.deactivate_window();
    ui.update(|window, _| window.activate_window());
    cx.run_until_parked();
    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().inputs.name.clone()),
        "x"
    );
    ui.simulate_keystrokes("r tab down");
    assert_eq!(cx.read(|cx| window.read(cx).unwrap().count), 0);
    assert!(ui.debug_bounds("Manual order").is_some());
}

#[test]
fn holding_enter_does_not_reopen_the_editor_or_menu_after_confirming() {
    let (_cx, _window, mut ui) = setup();
    for (trigger, content) in [("sort", "Manual order"), ("edit-name", "editor")] {
        click(&mut ui, trigger);
        assert!(ui.debug_bounds(content).is_some());
        ui.simulate_keystrokes("enter");
        assert!(ui.debug_bounds(content).is_none());
        let keystroke = gpui::Keystroke::parse("enter").unwrap();
        ui.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: true,
            prefer_character_input: false,
        });
        ui.simulate_event(gpui::KeyUpEvent { keystroke });
        assert!(ui.debug_bounds(content).is_none(), "{content} reopened");
    }
}

#[test]
fn clip_survives_silence_and_can_be_acknowledged_and_rearmed() {
    let (cx, _window, mut ui) = setup();
    let lit = |ui: &mut VisualTestContext| ui.debug_bounds("clip-lit-1").is_some();

    click(&mut ui, "meter-hit");
    assert!(lit(&mut ui));
    assert!(ui.debug_bounds("clip-lit-2").is_none());
    click(&mut ui, "meter-quiet");
    assert!(lit(&mut ui));

    click(&mut ui, "clip-lit-1");
    click(&mut ui, "meter-quiet");
    assert!(!lit(&mut ui));

    ui.simulate_resize(size(px(1440.), px(900.)));
    cx.run_until_parked();
    click(&mut ui, "meter-hit");
    assert!(lit(&mut ui));
    click(&mut ui, "meter-reset");
    assert!(!lit(&mut ui));
}

#[test]
fn meter_readings_follow_focus_and_hover_and_clip_is_keyboard_accessible() {
    let (cx, _window, mut ui) = setup();
    click(&mut ui, "meter-hit");

    ui.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let light = ui.debug_bounds("clip-lit-1").unwrap();
    ui.simulate_mouse_move(light.center(), None, Default::default());
    cx.background_executor
        .advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();

    assert!(ui.debug_bounds("clip-details").is_some());
    assert!(ui.debug_bounds("In 1 0.0 dBFS · Clip").is_some());

    let other = ui.debug_bounds("level-bar-2").unwrap();
    ui.simulate_mouse_move(other.center(), None, Default::default());
    assert!(ui.debug_bounds("In 2 0.0 dBFS").is_some());

    ui.simulate_mouse_move(gpui::point(px(0.), px(0.)), None, Default::default());
    click(&mut ui, "meter-1");
    ui.simulate_keystrokes("tab");
    let keystroke = gpui::Keystroke::parse("enter").unwrap();
    ui.simulate_event(KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    ui.simulate_event(gpui::KeyUpEvent { keystroke });
    assert!(ui.debug_bounds("clip-lit-1").is_none());
    assert!(ui.debug_bounds("In 1 0.0 dBFS").is_some());

    let output = ui.debug_bounds("level-bar-0").unwrap();
    ui.simulate_mouse_move(output.center(), None, Default::default());
    assert!(ui.debug_bounds("Out −30.0 dBFS").is_some());
    ui.simulate_mouse_move(gpui::point(px(0.), px(0.)), None, Default::default());
    assert!(ui.debug_bounds("In 1 0.0 dBFS").is_some());
}

#[test]
fn a_meter_shows_its_reading_on_pointer_entry_without_a_move_event() {
    let (_cx, _window, mut ui) = setup();
    let out = ui.debug_bounds("level-bar-0").unwrap().center();

    ui.simulate_mouse_down(out, gpui::MouseButton::Left, Default::default());
    ui.simulate_mouse_up(out, gpui::MouseButton::Left, Default::default());

    assert!(ui.debug_bounds("Out −30.0 dBFS").is_some());
}
