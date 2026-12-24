use crate::test_support::{click, setup};
use gpui::{point, px, MouseButton};
use std::time::Duration;

#[test]
fn transfer_choices_preview_commit_and_dismiss_without_shortcut_leaks() {
    let (cx, window, mut ui) = setup();
    let state = || {
        cx.read(|cx| {
            let c = &window.read(cx).unwrap().comparison;
            (
                c.trace(0).input,
                c.display.averages,
                c.display.smoothing,
                c.saved_ids().len(),
                c.pinned,
            )
        })
    };
    click(&mut ui, "input");
    ui.simulate_keystrokes("end c escape");
    assert!(ui.debug_bounds("input-option-2").is_none());
    assert_eq!(state(), (1, 4, 0.6, 0, true));
    click(&mut ui, "input");
    click(&mut ui, "input-option-2");
    assert_eq!(state().0, 3);
    click(&mut ui, "avg");
    ui.simulate_keystrokes("end up enter");
    assert_eq!(state().1, 8);
    click(&mut ui, "smooth");
    click(&mut ui, "smooth");
    assert!(ui.debug_bounds("smooth-option-0").is_none());
    click(&mut ui, "smooth");
    ui.simulate_keystrokes("home enter c");
    assert_eq!(state(), (3, 8, 1.6, 1, true));
    click(&mut ui, "input");
    click(&mut ui, "align");
    assert!(ui.debug_bounds("input-option-2").is_none());
    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().comparison.trace(0).delay),
        7.65
    );
}

#[test]
fn delay_click_edit_blur_step_and_sideways_drag() {
    let (cx, window, mut ui) = setup();
    let delay = || cx.read(|cx| window.read(cx).unwrap().comparison.trace(0).delay);
    click(&mut ui, "more");
    assert_eq!(delay(), 2.91);
    click(&mut ui, "delay");
    assert!(ui.debug_bounds("delay-editor").is_some());
    ui.simulate_keystrokes("c space escape");
    assert_eq!(delay(), 2.91);
    assert!(cx.read(|cx| {
        let app = window.read(cx).unwrap();
        app.comparison.pinned && app.comparison.saved_ids().is_empty() && !app.transport.paused
    }));
    click(&mut ui, "delay");
    ui.simulate_input("4.239");
    ui.simulate_keystrokes("enter");
    assert_eq!(delay(), 4.24);
    click(&mut ui, "delay");
    ui.simulate_input("100");
    click(&mut ui, "less");
    assert_eq!(delay(), 24.99);
    click(&mut ui, "align");
    assert_eq!(delay(), 2.94);
    for id in ["less", "more", "delay"] {
        let value = delay();
        let start = ui.debug_bounds(id).unwrap().center();
        let end = start - point(px(100.), px(5.));
        ui.simulate_mouse_down(start, MouseButton::Left, Default::default());
        ui.simulate_mouse_move(end, MouseButton::Left, Default::default());
        ui.simulate_mouse_up(end, MouseButton::Left, Default::default());
        assert!((delay() - (value - 1.).max(0.)).abs() < 0.0001);
        assert!(ui.debug_bounds("delay-editor").is_none());
    }
}

#[test]
fn capture_from_each_entry_point_and_suppress_shortcuts_while_typing() {
    let (cx, window, mut ui) = setup();
    let count = || cx.read(|cx| window.read(cx).unwrap().comparison.saved_ids().len());
    ui.simulate_keystrokes("ctrl-c shift-c alt-c");
    ui.simulate_event(gpui::KeyDownEvent {
        keystroke: gpui::Keystroke::parse("c").unwrap(),
        is_held: true,
        prefer_character_input: false,
    });
    assert_eq!(count(), 0);
    let selected = || {
        cx.read(|cx| {
            let c = &window.read(cx).unwrap().comparison;
            let take = c.trace(c.a());
            (take.name.clone(), take.delay)
        })
    };
    click(&mut ui, "more");
    ui.simulate_keystrokes("c");
    assert_eq!(selected(), ("Mic 1 · Take 1".into(), 2.91));
    click(&mut ui, "input");
    click(&mut ui, "input-option-2");
    click(&mut ui, "align");
    click(&mut ui, "capture");
    assert_eq!(selected(), ("Mic 3 · Take 2".into(), 7.65));
    click(&mut ui, "project-menu");
    ui.simulate_keystrokes("c");
    assert_eq!(count(), 2);
    click(&mut ui, "Capture live");
    assert_eq!(count(), 3);
    assert_eq!(selected(), ("Mic 3 · Take 3".into(), 7.65));
    click(&mut ui, "add-layout");
    ui.simulate_keystrokes("c space escape");
    assert_eq!(count(), 3);
    assert!(!cx.read(|cx| window.read(cx).unwrap().transport.paused));
}

#[test]
fn live_pause_hold_fade_and_slider_are_connected_to_the_demo_clock() {
    let (cx, window, mut ui) = setup();
    let state = || {
        cx.read(|cx| {
            let app = window.read(cx).unwrap();
            (
                app.transport.paused,
                app.transport.generated,
                app.transport.level,
                app.transport.fade,
                app.comparison.trace(0).time,
            )
        })
    };
    ui.simulate_keystrokes("space");
    cx.background_executor
        .advance_clock(Duration::from_millis(300));
    assert_eq!(state(), (true, true, -18, 1., 0.));
    click(&mut ui, "noise");
    click(&mut ui, "pause");
    assert_eq!(state(), (true, false, -18, 1., 0.));
    click(&mut ui, "noise");
    assert_eq!(state().3, 0.);
    cx.background_executor
        .advance_clock(Duration::from_millis(1200));
    assert_eq!(state(), (true, true, -18, 1., 0.));
    click(&mut ui, "pause");
    cx.background_executor
        .advance_clock(Duration::from_millis(300));
    assert!(state().4 > 0.);
    let start = ui.debug_bounds("output").unwrap().center();
    let end = start - point(px(250.), px(5.));
    ui.simulate_mouse_down(start, MouseButton::Left, Default::default());
    ui.simulate_mouse_move(end, MouseButton::Left, Default::default());
    ui.simulate_mouse_up(end, MouseButton::Left, Default::default());
    assert_eq!(state().2, -48);
    ui.simulate_keystrokes("end left");
    assert_eq!(state().2, -7);
}

#[test]
fn keyboard_activation_follows_control_focus_and_escape_cancels_drag() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "avg");
    ui.simulate_keystrokes("tab enter");
    ui.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("enter").unwrap(),
    });
    assert!(ui.debug_bounds("smooth-option-0").is_some());
    ui.simulate_keystrokes("down space");
    ui.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("space").unwrap(),
    });
    assert!(ui.debug_bounds("smooth-option-0").is_none());
    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().comparison.display.smoothing),
        0.25
    );
    ui.simulate_keystrokes("tab space");
    ui.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("space").unwrap(),
    });
    assert!(cx.read(|cx| {
        let app = window.read(cx).unwrap();
        app.comparison.saved_ids().len() == 1 && !app.transport.paused
    }));
    let start = ui.debug_bounds("delay").unwrap().center();
    let end = start - point(px(200.), px(5.));
    ui.simulate_mouse_down(start, MouseButton::Left, Default::default());
    ui.simulate_mouse_move(end, MouseButton::Left, Default::default());
    ui.simulate_keystrokes("escape");
    ui.simulate_mouse_up(end, MouseButton::Left, Default::default());
    assert!(cx.read(|cx| {
        let app = window.read(cx).unwrap();
        app.comparison.trace(0).delay == 2.90 && app.comparison.pinned
    }));
}

#[test]
fn clip_indicator_survives_hold_until_reset() {
    let (cx, window, mut ui) = setup();
    let clipped = || cx.read(|cx| window.read(cx).unwrap().transport.reference.clipped);
    click(&mut ui, "output");
    ui.simulate_keystrokes("end");
    cx.background_executor.advance_clock(Duration::from_secs(4));
    assert!(clipped());
    click(&mut ui, "noise");
    assert!(clipped());
    click(&mut ui, "ref-clip");
    assert!(!clipped());
}

#[test]
fn drag_window_keeps_the_opposite_edge_fixed() {
    let mut app = gpui::TestAppContext::single();
    let (_root, cx) = app.add_window_view(crate::AudioToolkitApp::new);
    let left = cx.debug_bounds("impulse-edge-0").unwrap().center();
    let right = cx.debug_bounds("impulse-edge-1").unwrap().center();
    let target = left + point(px(21.), px(0.));
    cx.simulate_mouse_down(left, MouseButton::Left, Default::default());
    cx.simulate_mouse_move(target, MouseButton::Left, Default::default());
    cx.simulate_mouse_up(target, MouseButton::Left, Default::default());
    let moved = cx.debug_bounds("impulse-edge-0").unwrap().center();
    assert!((moved.x - target.x).abs() <= px(1.));
    assert_eq!(cx.debug_bounds("impulse-edge-1").unwrap().center(), right);
}

#[test]
fn escape_restores_the_original_level_after_dragging_beyond_the_track() {
    let (cx, window, mut ui) = setup();
    let level = || cx.read(|cx| window.read(cx).unwrap().transport.level);
    let initial = level();
    let start = ui.debug_bounds("output").unwrap().center();
    let end = start - point(px(250.), px(10.));
    ui.simulate_mouse_down(start, MouseButton::Left, Default::default());
    ui.simulate_mouse_move(end, MouseButton::Left, Default::default());
    assert_eq!(level(), super::transport::MIN_LEVEL);
    ui.simulate_keystrokes("escape");
    ui.simulate_mouse_up(end, MouseButton::Left, Default::default());
    assert_eq!(level(), initial);
}

fn zoomed_setup() -> (
    gpui::TestAppContext,
    gpui::WindowHandle<crate::AudioToolkitApp>,
    gpui::VisualTestContext,
) {
    let (cx, window, mut ui) = setup();
    cx.simulate_window_resize(window.into(), audio_toolkit_shell::minimum_window_size());
    cx.run_until_parked();
    for id in [
        "settings",
        "interface-scale",
        "interface-scale-option-4",
        "settings-done",
    ] {
        click(&mut ui, id);
    }
    (cx, window, ui)
}

#[test]
fn tab_reveals_transfer_controls_at_maximum_zoom() {
    let (_cx, _, mut ui) = zoomed_setup();
    click(&mut ui, "align");
    let pane = ui.debug_bounds("pane-transfer").unwrap();
    for (key, id) in [
        ("tab", "avg"),
        ("tab", "smooth"),
        ("tab", "capture"),
        ("shift-tab", "smooth"),
        ("shift-tab", "avg"),
        ("shift-tab", "align"),
    ] {
        ui.simulate_keystrokes(key);
        let field = ui.debug_bounds(id).unwrap();
        assert!(
            field.top() >= pane.top() + px(audio_toolkit_tiling::TILE_HEADER_HEIGHT * 1.5)
                && field.bottom() <= pane.bottom(),
            "{id}: {field:?} {pane:?}"
        );
    }
}

fn dock_project_copy(ui: &mut gpui::VisualTestContext, target: &'static str) {
    let copy = gpui::Modifiers {
        alt: true,
        ..Default::default()
    };
    let start = ui.debug_bounds("grip-project").unwrap().center();
    ui.simulate_mouse_down(start, MouseButton::Left, copy);
    ui.simulate_mouse_move(start + point(px(12.), px(0.)), MouseButton::Left, copy);
    let end = ui.debug_bounds(target).unwrap().center();
    ui.simulate_mouse_move(end, MouseButton::Left, copy);
    ui.simulate_mouse_up(end, MouseButton::Left, copy);
}

#[test]
fn narrow_live_and_transfer_controls_fit_after_copying_project() {
    let (cx, window, mut ui) = zoomed_setup();
    for _ in 0..2 {
        dock_project_copy(&mut ui, "dock-Outer(Left)");
    }

    for (pane, id) in [
        ("pane-transport", "pause"),
        ("pane-transport", "noise"),
        ("pane-transfer", "mic-clip"),
        ("pane-transfer", "ref-clip"),
        ("pane-transfer", "align"),
    ] {
        let bounds = ui.debug_bounds(pane).unwrap();
        let control = ui.debug_bounds(id).unwrap();
        assert!(
            control.left() >= bounds.left() && control.right() <= bounds.right(),
            "{id}: {control:?} {bounds:?}"
        );
    }

    click(&mut ui, "noise");
    assert!(!cx.read(|cx| window.read(cx).unwrap().transport.generated));
    click(&mut ui, "noise");
    let track = ui.debug_bounds("output").unwrap();
    assert!(track.size.width > track.size.height * 1.5, "{track:?}");
    assert!(track.bottom() <= ui.debug_bounds("pane-transport").unwrap().bottom() + px(1.));
    click(&mut ui, "output");
    assert_eq!(cx.read(|cx| window.read(cx).unwrap().transport.level), -27);
    click(&mut ui, "align");
    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().comparison.trace(0).delay),
        2.94
    );
}

#[test]
fn tab_reveals_level_in_a_short_live_tile() {
    let (_cx, _, mut ui) = zoomed_setup();
    dock_project_copy(&mut ui, "dock-Outer(Top)");
    click(&mut ui, "pause");
    ui.simulate_keystrokes("tab tab");
    let pane = ui.debug_bounds("pane-transport").unwrap();
    let level = ui.debug_bounds("output").unwrap();
    assert!(
        level.bottom() <= pane.bottom() + px(1.),
        "{pane:?} {level:?}"
    );
    ui.simulate_keystrokes("shift-tab shift-tab");
    assert!(
        ui.debug_bounds("pause").unwrap().top()
            >= pane.top() + px(audio_toolkit_tiling::TILE_HEADER_HEIGHT * 1.5) - px(1.)
    );
}

#[test]
fn clicking_a_form_caption_keeps_the_space_shortcut() {
    let (cx, window, mut ui) = setup();
    let level = ui.debug_bounds("output").unwrap();
    ui.simulate_click(level.center() + point(px(0.), px(19.)), Default::default());
    ui.simulate_keystrokes("space");

    assert!(cx.read(|cx| window.read(cx).unwrap().transport.paused));
}

#[test]
fn tab_from_a_partly_scrolled_section_reveals_the_next_field() {
    let (cx, _, mut ui) = zoomed_setup();
    let pane = ui.debug_bounds("pane-transfer").unwrap();
    let avg = ui.debug_bounds("avg").unwrap();
    ui.simulate_event(gpui::ScrollEvent {
        position: pane.center(),
        delta: gpui::ScrollDelta::Pixels(point(px(0.), pane.bottom() - avg.bottom() - px(2.))),
        modifiers: Default::default(),
        touch_phase: gpui::TouchPhase::Moved,
        source: gpui::ScrollSource::Pointer,
    });
    cx.run_until_parked();
    assert!(ui.debug_bounds("smooth").unwrap().bottom() > pane.bottom());
    click(&mut ui, "avg");
    assert!(ui.debug_bounds("avg-option-0").is_some());
    ui.simulate_keystrokes("escape tab");

    assert!(ui.debug_bounds("smooth").unwrap().bottom() <= pane.bottom() + px(1.));
    ui.simulate_keystrokes("down");
    assert!(ui.debug_bounds("smooth-option-0").is_some());
}

#[test]
fn settings_shortcut_cancels_pending_delay_edit_and_keeps_keyboard_focus() {
    let (_cx, _window, mut ui) = setup();
    let delay = ui.debug_bounds("delay").unwrap().center();
    ui.simulate_mouse_down(delay, MouseButton::Left, Default::default());
    ui.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-,"
    } else {
        "ctrl-,"
    });
    ui.simulate_mouse_up(delay, MouseButton::Left, Default::default());

    assert!(ui.debug_bounds("settings-dialog").is_some());
    assert!(ui.debug_bounds("delay-editor").is_none());
    ui.simulate_keystrokes("escape");
    assert!(ui.debug_bounds("settings-dialog").is_none());
}
