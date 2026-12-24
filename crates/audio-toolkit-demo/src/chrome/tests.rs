use super::*;
use crate::layout::{Pane, TileId};
use crate::test_support::{click, setup};
use gpui::{px, VisualTestContext};

#[test]
fn project_menu_restores_focus_and_dispatches_to_the_workspace() {
    let (cx, window, mut ui) = setup();
    let project = ui.debug_bounds("project-menu").unwrap().center();
    ui.simulate_click(project, Default::default());
    assert!(ui.debug_bounds("Solo selected trace").is_some());
    ui.simulate_keystrokes("escape");
    assert!(ui.debug_bounds("Solo selected trace").is_none());
    ui.simulate_click(project, Default::default());
    let solo = ui.debug_bounds("Solo selected trace").unwrap().center();
    ui.simulate_click(solo, Default::default());
    assert!(ui.debug_bounds("Solo selected trace").is_none());
    assert!(cx.read(|cx| window.read(cx).unwrap().comparison.visible().count() == 1));
}

#[test]
fn settings_toggle_shortcuts_and_dismiss_outside() {
    let (cx, window, mut ui) = setup();
    let gear = ui.debug_bounds("settings").unwrap().center();
    ui.simulate_click(gear, Default::default());
    click(&mut ui, "Minor frequency lines");
    click(&mut ui, "Coherence overlay");
    cx.read(|cx| {
        let data = &window.read(cx).unwrap().comparison;
        assert!(!data.display.minor_grid);
        assert!(data.display.coherence_overlay);
    });
    let toggle = ui.debug_bounds("Status bar shortcuts").unwrap().center();
    assert!(ui.debug_bounds("shortcut-C").is_some());
    ui.simulate_click(toggle, Default::default());
    assert!(ui.debug_bounds("shortcut-C").is_none());
    click(&mut ui, "settings-audio");
    assert!(ui.debug_bounds("simulated-audio").is_some());
    click(&mut ui, "settings-general");
    click(&mut ui, "grip-project");
    assert!(ui.debug_bounds("Status bar shortcuts").is_none());
}

#[test]
fn graph_menus_commit_and_cancel_without_moving_the_cursor() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "range");
    ui.simulate_keystrokes("end escape");
    assert_eq!(
        cx.read(|cx| window
            .read(cx)
            .unwrap()
            .workspace
            .layout()
            .active()
            .unwrap()
            .settings
            .range),
        18.
    );
    click(&mut ui, "range");

    cx.simulate_window_resize(window.into(), audio_toolkit_shell::default_window_size());
    cx.run_until_parked();
    ui.simulate_scale_factor_change(1.25);
    cx.run_until_parked();

    click(&mut ui, "range-option-2");
    click(&mut ui, "wrap");
    ui.simulate_keystrokes("end enter");
    click(&mut ui, "history-span");
    click(&mut ui, "history-span-option-0");
    click(&mut ui, "duration");
    click(&mut ui, "duration-option-3");
    cx.read(|cx| {
        let app = window.read(cx).unwrap();
        let tile = |p: Pane| app.workspace.layout().tile(TileId(p as usize)).unwrap();
        assert_eq!(tile(Pane::Magnitude).settings.range, 24.);
        assert_eq!(tile(Pane::Phase).settings.wrap, 360.);
        assert_eq!(app.history.span, 5.);
        assert_eq!(
            app.comparison
                .impulse_duration(tile(Pane::Impulse).settings.impulse_duration),
            Some(24)
        );
        assert!(app.comparison.pinned);
        assert_eq!(app.comparison.cursor_hz, 1600.);
    });
}

#[test]
fn trace_context_menu_supports_keyboard_and_pointer() {
    let (cx, window, mut ui) = setup();
    let point = ui.debug_bounds("trace-5").unwrap().center();
    let open = |ui: &mut VisualTestContext| {
        ui.simulate_mouse_down(point, gpui::MouseButton::Right, Default::default());
        ui.simulate_mouse_up(point, gpui::MouseButton::Right, Default::default());
        assert!(ui.debug_bounds("Set as B").is_some());
    };
    open(&mut ui);
    ui.simulate_keystrokes("down enter");
    assert!(ui.debug_bounds("Set as B").is_none());
    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().comparison.b()),
        Some(5)
    );
    open(&mut ui);

    ui.simulate_scale_factor_change(1.25);
    cx.simulate_window_resize(window.into(), audio_toolkit_shell::default_window_size());
    cx.run_until_parked();

    let popup = ui.debug_bounds("popup-menu").unwrap();
    assert!((popup.left() - point.x).abs() <= gpui::px(1.));
    assert!((popup.top() - point.y).abs() <= gpui::px(1.));
    click(&mut ui, "Solo trace");
    assert_eq!(
        cx.read(|cx| window
            .read(cx)
            .unwrap()
            .comparison
            .visible()
            .collect::<Vec<_>>()),
        [5]
    );
}

fn double_click(ui: &mut VisualTestContext, selector: &'static str) {
    let position = ui.debug_bounds(selector).unwrap().center();
    ui.simulate_click(position, Default::default());
    ui.simulate_event(gpui::MouseDownEvent {
        position,
        button: gpui::MouseButton::Left,
        modifiers: Default::default(),
        click_count: 2,
        first_mouse: false,
    });
    ui.simulate_event(gpui::MouseUpEvent {
        position,
        button: gpui::MouseButton::Left,
        modifiers: Default::default(),
        click_count: 2,
    });
    assert!(ui.debug_bounds("name-editor").is_some());
}

#[test]
fn layouts_share_comparison_and_keyboard_navigation_is_scoped_to_tabs() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "trace-4");
    let b = ui.debug_bounds("trace-6").unwrap().center();
    ui.simulate_click(
        b,
        gpui::Modifiers {
            shift: true,
            ..Default::default()
        },
    );
    let cursor = ui.debug_bounds("pane-magnitude").unwrap().center();
    ui.simulate_click(cursor, Default::default());
    ui.simulate_mouse_move(cursor, None, Default::default());
    ui.simulate_click(cursor, Default::default());
    let state = || {
        cx.read(|cx| {
            let c = &window.read(cx).unwrap().comparison;
            (c.a(), c.b(), c.cursor_hz, c.pinned)
        })
    };
    let pinned = state();
    assert_eq!((pinned.0, pinned.1, pinned.3), (4, Some(6), true));
    assert_ne!(pinned.2, 1600.);
    click(&mut ui, "layout-1");
    assert!(ui.debug_bounds("grip-project").is_none());
    ui.simulate_keystrokes("right");
    assert!(ui.debug_bounds("grip-transport").is_none());
    ui.simulate_keystrokes("end");
    assert!(ui.debug_bounds("grip-rta").is_some());
    ui.simulate_keystrokes("right");
    assert!(ui.debug_bounds("grip-inspector").is_some());
    ui.simulate_keystrokes("left");
    click(&mut ui, "banding");
    ui.simulate_keystrokes("home enter");
    assert_eq!(
        cx.read(|cx| window
            .read(cx)
            .unwrap()
            .workspace
            .layout()
            .active()
            .unwrap()
            .settings
            .banding),
        3
    );
    assert!(ui.debug_bounds("grip-rta").is_some());
    click(&mut ui, "layout-3");
    ui.simulate_keystrokes("home");
    assert_eq!(state(), pinned);
}

#[test]
fn copies_rename_inline_reset_independently_and_can_be_removed() {
    let (cx, window, mut ui) = setup();
    let tab = || cx.read(|cx| window.read(cx).unwrap().workspace.name().to_owned());
    click(&mut ui, "layout-1");
    click(&mut ui, "add-layout");
    assert!(ui.debug_bounds("name-editor").is_some());
    ui.simulate_keystrokes("s p a c e left backspace enter");
    assert_eq!(tab(), "spae");
    click(&mut ui, "name-phase");
    click(&mut ui, "pick-rta");
    assert!(ui.debug_bounds("grip-rta").is_some());
    click(&mut ui, "layout-1");
    assert!(ui.debug_bounds("grip-phase").is_some());
    click(&mut ui, "layout-4");
    assert!(ui.debug_bounds("grip-rta").is_some());
    ui.dispatch_action(ResetLayout);
    assert!(ui.debug_bounds("grip-phase").is_some());
    click(&mut ui, "project-menu");
    click(&mut ui, "Remove layout");
    assert_eq!(tab(), "Spectrum");
    assert!(ui.debug_bounds("layout-4").is_none());
    click(&mut ui, "project-menu");
    assert!(ui.debug_bounds("Remove layout").is_none());
}

#[test]
fn escape_and_blank_names_cancel_without_touching_workspace_shortcuts() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "layout-2");
    for keys in ["x space escape", "space enter"] {
        click(&mut ui, "add-layout");
        ui.simulate_keystrokes(keys);
        assert!(ui.debug_bounds("layout-4").is_none());
        assert!(ui.debug_bounds("name-editor").is_none());
        assert_eq!(
            cx.read(|cx| window.read(cx).unwrap().workspace.selected()),
            2
        );
    }
    double_click(&mut ui, "layout-2");
    ui.simulate_keystrokes("d escape");
    assert!(cx.read(|cx| window.read(cx).unwrap().comparison.pinned));
    double_click(&mut ui, "layout-2");
    ui.simulate_keystrokes("backspace enter");
    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().workspace.name().to_owned()),
        "Impulse"
    );
    double_click(&mut ui, "layout-2");
    ui.simulate_keystrokes("h i");
    click(&mut ui, "layout-1");
    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().workspace.title()),
        "Monitor 02 · Transfer · Audio Toolkit"
    );
    click(&mut ui, "layout-2");
    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().workspace.name().to_owned()),
        "hi"
    );
}

#[test]
fn project_rename_from_menu_and_double_click_commits_on_blur() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "project-menu");
    click(&mut ui, "Rename project");
    ui.simulate_keystrokes("space a space b space enter");
    let title = || cx.read(|cx| window.read(cx).unwrap().workspace.title());
    assert_eq!(title(), "a b · Compare · Audio Toolkit");
    double_click(&mut ui, "project-menu");
    ui.simulate_keystrokes("c");
    click(&mut ui, "grip-project");
    assert!(ui.debug_bounds("name-editor").is_none());
    assert_eq!(title(), "c · Compare · Audio Toolkit");
}

#[test]
fn long_names_are_clipped_and_selected_tabs_scroll_into_view() {
    let (cx, window, mut ui) = setup();
    cx.write_to_clipboard(gpui::ClipboardItem::new_string("W".repeat(45)));
    for _ in 0..5 {
        click(&mut ui, "add-layout");
        ui.simulate_keystrokes("ctrl-v enter");
        assert_eq!(
            cx.read(|cx| window.read(cx).unwrap().workspace.name().len()),
            40
        );
    }
    let add = ui.debug_bounds("add-layout").unwrap();
    let last = ui.debug_bounds("layout-8").unwrap();
    assert!(last.size.width <= px(155.));
    assert!(last.right() <= add.left());
    assert!(add.right() < ui.debug_bounds("audio-device").unwrap().left());
    ui.simulate_keystrokes("home");
    let first = ui.debug_bounds("layout-0").unwrap();
    assert!(first.left() > ui.debug_bounds("project-menu").unwrap().right());
    ui.simulate_keystrokes("end");
    assert_eq!(ui.debug_bounds("layout-8").unwrap(), last);
}

#[test]
fn unicode_paste_and_deletion_use_whole_graphemes() {
    let (cx, window, mut ui) = setup();
    double_click(&mut ui, "layout-0");
    cx.write_to_clipboard(gpui::ClipboardItem::new_string("Mic\n🎙️á".into()));
    ui.simulate_keystrokes("ctrl-v backspace enter");
    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().workspace.name().to_owned()),
        "Mic 🎙️"
    );
}

#[test]
fn clicking_another_tab_commits_the_copy_name_on_the_original_tab() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "add-layout");
    ui.simulate_keystrokes("n e w");
    click(&mut ui, "layout-1");
    assert!(ui.debug_bounds("name-editor").is_none());
    cx.read(|cx| {
        let tabs = &window.read(cx).unwrap().workspace;
        assert_eq!(tabs.name(), "Transfer");
        assert_eq!(tabs.names().last(), Some("new"));
    });
}

#[test]
fn keyboard_can_reach_a_project_command_and_return_to_the_editor() {
    let (_cx, _window, mut ui) = setup();
    click(&mut ui, "project-menu");
    ui.simulate_keystrokes("down enter");
    ui.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("enter").unwrap(),
    });
    assert!(ui.debug_bounds("name-editor").is_some());
    ui.simulate_keystrokes("escape");
    assert!(ui.debug_bounds("name-editor").is_none());
}

#[test]
fn settings_zoom_keeps_audio_and_dividers_at_the_pointer() {
    let (cx, window, mut ui) = setup();
    cx.simulate_window_resize(window.into(), audio_toolkit_shell::default_window_size());
    ui.simulate_scale_factor_change(1.25);
    cx.run_until_parked();

    click(&mut ui, "settings");
    click(&mut ui, "interface-scale");
    ui.simulate_keystrokes("down down enter");
    assert!((ui.debug_bounds("settings").unwrap().size.width - px(23. * 1.25)).abs() <= px(1.));
    click(&mut ui, "audio-device");
    assert!(ui.debug_bounds("settings-dialog").is_none());
    assert!(ui.debug_bounds("simulated-audio").is_some());
    ui.simulate_keystrokes("escape");

    let start = ui.debug_bounds("divider-Sidebar").unwrap().center();
    let end = start + gpui::point(px(50.), px(0.));
    ui.simulate_mouse_down(start, gpui::MouseButton::Left, Default::default());
    ui.simulate_mouse_move(end, gpui::MouseButton::Left, Default::default());
    ui.simulate_mouse_up(end, gpui::MouseButton::Left, Default::default());
    assert!((ui.debug_bounds("divider-Sidebar").unwrap().center().x - end.x).abs() <= px(1.));
}

#[test]
fn settings_shortcut_replaces_a_popup_and_leaves_quick_audio_available() {
    let (_cx, _window, mut ui) = setup();
    click(&mut ui, "project-menu");
    ui.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-,"
    } else {
        "ctrl-,"
    });
    assert!(ui.debug_bounds("Solo selected trace").is_none());
    assert!(ui.debug_bounds("settings-dialog").is_some());
    ui.simulate_keystrokes("escape");
    click(&mut ui, "audio-device");
    assert!(ui.debug_bounds("settings-dialog").is_none());
    assert!(ui.debug_bounds("simulated-audio").is_some());
}

#[test]
fn editor_actions_undo_and_redo_without_changing_the_layout() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "name-phase");
    click(&mut ui, "pick-rta");
    double_click(&mut ui, "project-menu");
    assert!(!ui.update(|window, cx| window.is_action_available(&Undo, cx)));
    ui.simulate_keystrokes("a b c");
    ui.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-z cmd-shift-z cmd-z"
    } else {
        "ctrl-z ctrl-y ctrl-z"
    });
    ui.simulate_keystrokes("enter");
    cx.read(|cx| assert_eq!(window.read(cx).unwrap().workspace.project(), Some("ab")));
    assert!(ui.debug_bounds("grip-rta").is_some());
    ui.simulate_keystrokes("ctrl-z");
    assert!(ui.debug_bounds("grip-phase").is_some());
}

#[test]
fn editor_actions_share_selection_and_clipboard_with_the_keyboard() {
    use audio_toolkit_ui::edit;
    let (cx, window, mut ui) = setup();
    double_click(&mut ui, "project-menu");
    ui.simulate_keystrokes("m i c");
    ui.dispatch_action(edit::SelectAll);
    ui.dispatch_action(edit::Cut);
    ui.dispatch_action(edit::Paste);
    ui.simulate_keystrokes("shift-left");
    ui.dispatch_action(edit::Copy);
    ui.dispatch_action(edit::DeleteSelection);
    ui.simulate_keystrokes("x");
    ui.dispatch_action(edit::Paste);
    ui.simulate_keystrokes("enter");

    cx.read(|cx| assert_eq!(window.read(cx).unwrap().workspace.project(), Some("mixc")));
    assert!(!ui.update(|window, cx| window.is_action_available(&edit::Paste, cx)));
}

#[test]
fn settings_shortcut_commits_and_removes_the_active_editor() {
    let (cx, window, mut ui) = setup();
    let shortcut = if cfg!(target_os = "macos") {
        "cmd-,"
    } else {
        "ctrl-,"
    };

    double_click(&mut ui, "project-menu");
    ui.simulate_input("Desk");
    ui.simulate_keystrokes(shortcut);

    assert!(ui.debug_bounds("settings-dialog").is_some());
    cx.read(|cx| assert_eq!(window.read(cx).unwrap().workspace.project(), Some("Desk")));
    assert!(ui.debug_bounds("name-editor").is_none());
    ui.simulate_keystrokes("escape");

    click(&mut ui, "delay");
    ui.simulate_input("3.45");
    ui.simulate_keystrokes(shortcut);

    assert!(ui.debug_bounds("settings-dialog").is_some());
    cx.read(|cx| assert_eq!(window.read(cx).unwrap().comparison.trace(0).delay, 3.45));
    assert!(ui.debug_bounds("delay-editor").is_none());
    ui.simulate_keystrokes("escape");
    assert!(ui.debug_bounds("settings-dialog").is_none());
}
