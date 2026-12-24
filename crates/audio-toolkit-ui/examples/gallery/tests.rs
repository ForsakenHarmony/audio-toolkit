use super::*;
use audio_toolkit_audio_ui::LevelMeters;
use audio_toolkit_units::SamplePeak;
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
    assert!(ui.debug_bounds("Manual order").is_some());

    click(&mut ui, "increment");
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

fn press_key(ui: &mut VisualTestContext, key: &'static str) -> gpui::Keystroke {
    let keystroke = gpui::Keystroke::parse(key).unwrap();
    ui.simulate_event(KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    keystroke
}

#[test]
fn clip_has_a_warning_tooltip_and_can_be_cleared_by_keyboard() {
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
    ui.simulate_mouse_move(gpui::point(px(0.), px(0.)), None, Default::default());
    click(&mut ui, "meter-1");
    ui.simulate_keystrokes("tab");
    let keystroke = press_key(&mut ui, "enter");
    ui.simulate_event(gpui::KeyUpEvent { keystroke });
    assert!(ui.debug_bounds("clip-lit-1").is_none());
}

#[test]
fn channel_readings_are_available_to_screen_readers() {
    let (cx, _window, mut ui) = setup();
    ui.simulate_accessibility_activation();
    cx.run_until_parked();
    click(&mut ui, "meter-hit");

    let tree = ui.update(|window, _| window.debug_a11y_tree_json().unwrap());

    assert!(tree.contains("Out −30.0 dBFS"));
    assert!(tree.contains("In 1 0.0 dBFS · Clip"));
    assert!(tree.contains("In 2 0.0 dBFS"));
}

#[test]
fn acknowledging_the_previous_frame_cannot_clear_a_new_sweeps_hit() {
    let (cx, _window, mut ui) = setup();
    click(&mut ui, "meter-hit");
    let reset = ui.debug_bounds("meter-reset").unwrap().center();
    let hit = ui.debug_bounds("meter-hit").unwrap().center();
    let light = ui.debug_bounds("clip-lit-1").unwrap().center();

    // Dispatch all three clicks before GPUI can replace the old light's handler.
    ui.update(|window, cx| {
        for position in [reset, hit, light] {
            window.dispatch_event(
                gpui::PlatformInput::MouseDown(gpui::MouseDownEvent {
                    position,
                    button: gpui::MouseButton::Left,
                    click_count: 1,
                    ..Default::default()
                }),
                cx,
            );
            window.dispatch_event(
                gpui::PlatformInput::MouseUp(gpui::MouseUpEvent {
                    position,
                    button: gpui::MouseButton::Left,
                    click_count: 1,
                    ..Default::default()
                }),
                cx,
            );
        }
    });
    cx.run_until_parked();

    assert!(ui.debug_bounds("clip-lit-1").is_some());
}

fn lit_meters() -> (TestAppContext, WindowHandle<LevelMeters>, VisualTestContext) {
    let mut cx = TestAppContext::single();
    let window = cx.open_window(size(px(320.), px(130.)), |_, cx| {
        let mut meters = LevelMeters::new(&[0, 1], cx);
        hit_both_inputs(&mut meters, cx);
        meters
    });
    let ui = VisualTestContext::from_window(window.into(), &cx);
    (cx, window, ui)
}

fn hit_both_inputs(meters: &mut LevelMeters, cx: &mut Context<LevelMeters>) {
    let hit = SamplePeak::measure(&[1.]);
    meters.set_input(0, hit, 1, cx);
    meters.set_input(1, hit, 1, cx);
}

#[test]
fn a_clip_press_cannot_carry_over_to_a_new_sweep_after_redraw() {
    let (mut cx, window, mut ui) = lit_meters();
    let light = ui.debug_bounds("clip-lit-1").unwrap().center();

    ui.simulate_mouse_down(light, gpui::MouseButton::Left, Default::default());
    window
        .update(&mut cx, |meters, _, cx| {
            meters.reset(cx);
            hit_both_inputs(meters, cx);
        })
        .unwrap();
    cx.run_until_parked();
    ui.simulate_mouse_up(light, gpui::MouseButton::Left, Default::default());

    assert!(ui.debug_bounds("clip-lit-1").is_some());
    click(&mut ui, "clip-lit-1");
    assert!(ui.debug_bounds("clip-lit-1").is_none());
    assert!(ui.debug_bounds("clip-lit-2").is_some());
}

#[test]
fn a_new_sweep_keeps_clip_focus_but_discards_the_held_key() {
    for key in ["enter", "space"] {
        let (mut cx, window, mut ui) = lit_meters();
        ui.update(|window, _| window.activate_window());
        cx.run_until_parked();
        click(&mut ui, "meter-1");
        ui.update(|window, cx| window.focus_next(cx));
        let keystroke = press_key(&mut ui, key);

        window
            .update(&mut cx, |meters, _, cx| meters.reset(cx))
            .unwrap();
        cx.run_until_parked();
        window
            .update(&mut cx, |meters, _, cx| hit_both_inputs(meters, cx))
            .unwrap();
        cx.run_until_parked();
        ui.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: true,
            prefer_character_input: false,
        });
        ui.simulate_event(gpui::KeyUpEvent { keystroke });

        assert!(ui.debug_bounds("clip-lit-1").is_some());
        let keystroke = press_key(&mut ui, key);
        ui.simulate_event(gpui::KeyUpEvent { keystroke });
        assert!(ui.debug_bounds("clip-lit-1").is_none());
        assert!(ui.debug_bounds("clip-lit-2").is_some());
    }
}

#[test]
fn sort_menu_stays_under_its_button_when_the_gallery_recenters() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "sort");

    ui.simulate_scale_factor_change(1.25);
    cx.simulate_window_resize(window.into(), shell::default_window_size());
    cx.run_until_parked();

    let button = ui.debug_bounds("sort").unwrap();
    let menu = ui.debug_bounds("popup-menu").unwrap();
    assert!((button.left() - menu.left()).abs() <= px(1.));
    assert!((button.bottom() - menu.top()).abs() <= px(1.));
    click(&mut ui, "Manual order");
    assert_eq!(cx.read(|cx| window.read(cx).unwrap().sort), "Manual order");
}
