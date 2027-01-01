use super::*;
use std::time::SystemTime;

#[test]
fn single_line_inputs_match_capture_before_during_and_after_editing() {
    for size in [shell::minimum_window_size(), shell::default_window_size()] {
        let (cx, window, mut ui) = setup();
        cx.simulate_window_resize(window.into(), size);
        cx.run_until_parked();
        click(&mut ui, "capture-sweep");
        finish_capture(&cx);
        click(&mut ui, "position-notes");

        for zoom in [false, true] {
            if zoom {
                set_maximum_zoom(&mut ui);
            }
            let height = ui.debug_bounds("input").unwrap().size.height;
            for field in ["capture-audio-setup", "speaker", "horizontal", "notes"] {
                assert_eq!(
                    ui.debug_bounds(field).unwrap().size.height,
                    height,
                    "{field}"
                );
            }

            click(&mut ui, "speaker");
            assert_eq!(
                ui.debug_bounds("detail-editor").unwrap().size.height,
                height
            );
            ui.simulate_keystrokes("l enter");
            assert_eq!(ui.debug_bounds("speaker").unwrap().size.height, height);

            click(&mut ui, "sweep-1");
            ui.simulate_keystrokes("f2");
            assert_eq!(
                ui.debug_bounds("project-editor").unwrap().size.height,
                height
            );
            ui.simulate_keystrokes("escape");
        }
    }
}

#[test]
fn capture_then_describe_two_sweeps_independently() {
    for size in [shell::minimum_window_size(), shell::default_window_size()] {
        let (cx, window, mut ui) = setup();
        cx.simulate_window_resize(window.into(), size);
        cx.run_until_parked();
        let start = SystemTime::now();
        for _ in 0..2 {
            click(&mut ui, "capture-sweep");
            finish_capture(&cx);
            assert!(ui.debug_bounds("Captured").is_some());
            assert!(ui.debug_bounds("position-name").is_none());
        }
        let end = SystemTime::now();

        click(&mut ui, "position-notes");
        for (field, keys) in [
            ("speaker", "r enter"),
            ("position-name", "o f f enter"),
            ("vertical", "1 5 enter"),
            ("distance", "2 . 5 enter"),
            ("notes", "c a b"),
        ] {
            click(&mut ui, field);
            ui.simulate_keystrokes(keys);
        }
        click(&mut ui, "sweep-1");
        click(&mut ui, "speaker");
        ui.simulate_keystrokes("l enter");
        click(&mut ui, "horizontal");
        ui.simulate_keystrokes("0 enter");
        click(&mut ui, "notes");
        ui.simulate_keystrokes("a x i s enter");
        click(&mut ui, "sweep-1");
        ui.simulate_keystrokes("f2 a enter");
        folders::drag_to(&mut ui, "sweep-1", "drop-new-folder");
        ui.simulate_keystrokes("n e a r enter");

        cx.read(|cx| {
            let project = &window.read(cx).unwrap().project;
            assert_eq!(project.sweeps().len(), 2);
            let one = project.sweep(0);
            let two = project.sweep(1);
            for item in [one, two] {
                assert!((start..=end).contains(&item.captured_at));
            }
            assert_eq!(project.folder(one.folder).name, "near");
            assert_eq!(one.name.as_deref(), Some("a"));
            assert_eq!(one.details.speaker, "l");
            assert_eq!(one.details.position.horizontal_degrees, Some(0.));
            assert_eq!(one.details.position.vertical_degrees, None);
            assert_eq!(one.details.notes, "axis");
            assert_eq!(two.details.speaker, "r");
            assert_eq!(two.details.position.name, "off");
            assert_eq!(two.details.position.horizontal_degrees, None);
            assert_eq!(two.details.position.vertical_degrees, Some(15.));
            assert_eq!(two.details.position.distance_m, Some(2.5));
            assert_eq!(two.details.notes, "cab");
        });
    }
}

#[test]
fn angles_accept_signed_decimals_and_distinguish_zero_from_a_cleared_value() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    click(&mut ui, "position-notes");
    let angle = || {
        cx.read(|cx| {
            window
                .read(cx)
                .unwrap()
                .project
                .sweep(0)
                .details
                .position
                .horizontal_degrees
        })
    };

    click(&mut ui, "horizontal");
    ui.simulate_keystrokes("- 1 5 , 5 enter");
    assert_eq!(angle(), Some(-15.5));
    click(&mut ui, "horizontal");
    ui.simulate_keystrokes("n a n enter");
    assert!(ui.debug_bounds("detail-editor").is_some());
    ui.simulate_keystrokes("escape");
    assert_eq!(angle(), Some(-15.5));

    click(&mut ui, "horizontal");
    ui.simulate_keystrokes("- 0 enter");
    click(&mut ui, "horizontal");
    ui.simulate_keystrokes("0 enter");
    assert_eq!(angle().unwrap().to_string(), "0");

    click(&mut ui, "horizontal");
    ui.simulate_keystrokes("backspace enter");
    assert_eq!(angle(), None);
    ui.dispatch_action(shell::Undo);
    assert_eq!(angle(), Some(0.));
    ui.dispatch_action(shell::Redo);
    assert_eq!(angle(), None);
}

#[test]
fn tab_commits_and_moves_between_fields_in_a_scrolled_inspector() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    click(&mut ui, "position-notes");
    click(&mut ui, "speaker");
    ui.simulate_keystrokes("a tab");
    let inspector = ui.debug_bounds("pane-inspector").unwrap();
    scroll_project(&cx, &mut ui, inspector.center(), -260.);

    ui.simulate_keystrokes("tab");

    let field = ui.debug_bounds("detail-editor").unwrap();
    assert!(field.top() >= inspector.top() + px(audio_toolkit_tiling::TILE_HEADER_HEIGHT));
    ui.simulate_keystrokes("0 enter");
    cx.read(|cx| {
        let details = window.read(cx).unwrap().project.sweep(0).details;
        assert_eq!(details.speaker, "a");
        assert_eq!(details.position.horizontal_degrees, Some(0.));
    });
}

#[test]
fn invalid_distance_does_not_follow_selection_or_block_the_next_capture() {
    let (cx, window, mut ui) = setup();
    for _ in 0..2 {
        click(&mut ui, "capture-sweep");
        finish_capture(&cx);
    }
    click(&mut ui, "position-notes");
    click(&mut ui, "distance");
    ui.simulate_keystrokes("- 1 enter");
    assert!(ui.debug_bounds("detail-editor").is_some());

    click(&mut ui, "sweep-1");
    ui.simulate_keystrokes("escape");
    click(&mut ui, "sweep-1");
    ui.simulate_keystrokes("c");
    finish_capture(&cx);

    cx.read(|cx| {
        let project = &window.read(cx).unwrap().project;
        assert_eq!(project.sweeps().len(), 3);
        assert!(project.sweeps().iter().all(|row| project
            .sweep(row.id)
            .details
            .position
            .distance_m
            .is_none()));
    });
}

#[test]
fn rejected_edit_reveals_the_field_and_error_after_scrolling_away() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    click(&mut ui, "position-notes");
    click(&mut ui, "distance");
    ui.simulate_keystrokes("- 1");
    let inspector = ui.debug_bounds("pane-inspector").unwrap();
    scroll_project(&cx, &mut ui, inspector.center(), -300.);
    assert!(ui.debug_bounds("detail-editor").unwrap().bottom() < inspector.top());

    click(&mut ui, "capture-sweep");
    cx.run_until_parked();

    let editor = ui.debug_bounds("detail-editor").unwrap();
    assert!(editor.top() >= inspector.top() + px(audio_toolkit_tiling::TILE_HEADER_HEIGHT));
    let error = ui.debug_bounds("detail-error").unwrap();
    assert!(error.top() >= editor.bottom() && error.bottom() <= inspector.bottom());
    ui.simulate_keystrokes("ctrl-a 2 enter");
    cx.read(|cx| {
        let project = &window.read(cx).unwrap().project;
        assert!(!project.busy());
        assert_eq!(project.sweep(0).details.position.distance_m, Some(2.));
    });
}

#[test]
fn clicking_the_next_field_commits_a_correction_before_the_error_disappears() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    click(&mut ui, "position-notes");
    click(&mut ui, "horizontal");
    ui.simulate_keystrokes("x enter backspace 5");

    click(&mut ui, "vertical");
    ui.simulate_keystrokes("3 enter");

    cx.read(|cx| {
        let position = &window.read(cx).unwrap().project.sweep(0).details.position;
        assert_eq!(position.horizontal_degrees, Some(5.));
        assert_eq!(position.vertical_degrees, Some(3.));
    });
}

#[test]
fn clicking_position_opens_it_even_when_the_speaker_name_wraps_on_commit() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    click(&mut ui, "position-notes");
    click(&mut ui, "speaker");
    let speaker = "Left loudspeaker with a replacement high frequency driver";
    ui.simulate_input(speaker);

    click(&mut ui, "position-name");
    ui.simulate_keystrokes("c enter");

    cx.read(|cx| {
        let project = &window.read(cx).unwrap().project;
        let details = project.sweep(0).details;
        assert_eq!(details.speaker, speaker);
        assert_eq!(details.position.name, "c");
        assert!(!project.busy());
    });
}

#[test]
fn tab_reveals_the_next_field_after_a_position_name_wraps_at_maximum_zoom() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    set_maximum_zoom(&mut ui);
    click(&mut ui, "position-notes");
    click(&mut ui, "position-name");
    ui.simulate_input("Rear balcony centre, first row above the main listening area");

    ui.simulate_keystrokes("tab");

    let inspector = ui.debug_bounds("pane-inspector").unwrap();
    let horizontal = ui.debug_bounds("detail-editor").unwrap();
    assert!(
        horizontal.bottom() <= inspector.bottom(),
        "{horizontal:?} outside {inspector:?}"
    );
    ui.simulate_keystrokes("3 enter");
    cx.read(|cx| {
        let details = window.read(cx).unwrap().project.sweep(0).details;
        assert_eq!(details.position.horizontal_degrees, Some(3.));
    });
}

#[test]
fn moving_the_pointer_during_activation_keeps_the_whole_value_selected() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    click(&mut ui, "position-notes");
    click(&mut ui, "horizontal");
    ui.simulate_keystrokes("1 5 enter");

    let field = ui.debug_bounds("horizontal").unwrap();
    let start = gpui::point(field.left() + px(9.), field.center().y);
    let end = start + gpui::point(px(1.), px(0.));
    history::drag(&mut ui, start, end);
    ui.simulate_keystrokes("3 0 enter");

    cx.read(|cx| {
        let details = window.read(cx).unwrap().project.sweep(0).details;
        assert_eq!(details.position.horizontal_degrees, Some(30.));
    });
}

#[test]
fn dragging_inside_an_open_editor_selects_text_for_replacement() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    click(&mut ui, "position-notes");
    click(&mut ui, "speaker");
    ui.simulate_input("Left");

    let editor = ui.debug_bounds("detail-editor").unwrap();
    let start = gpui::point(editor.left() + px(3.), editor.center().y);
    history::drag(&mut ui, start, editor.center());
    ui.simulate_input("Right");
    ui.simulate_keystrokes("enter");

    cx.read(|cx| {
        assert_eq!(
            window.read(cx).unwrap().project.sweep(0).details.speaker,
            "Right"
        );
    });
}

#[test]
fn a_scrolled_editor_cannot_hide_an_invalid_edit_behind_another_sweep() {
    let (cx, window, mut ui) = setup();
    for _ in 0..2 {
        click(&mut ui, "capture-sweep");
        finish_capture(&cx);
    }
    click(&mut ui, "position-notes");
    click(&mut ui, "distance");
    ui.simulate_keystrokes("- 1");
    let inspector = ui.debug_bounds("pane-inspector").unwrap();
    let editor = ui.debug_bounds("detail-editor").unwrap();
    let sweep = ui.debug_bounds("sweep-1").unwrap();
    let target = gpui::point(editor.left() + px(10.), sweep.center().y);
    scroll_project(
        &cx,
        &mut ui,
        inspector.center(),
        (target.y - editor.center().y).into(),
    );
    let hidden = ui.debug_bounds("detail-editor").unwrap();
    assert!(
        hidden.contains(&target) && sweep.contains(&target),
        "{target:?} {hidden:?} {sweep:?}"
    );

    ui.simulate_mouse_down(target, gpui::MouseButton::Right, Default::default());
    ui.simulate_mouse_up(target, gpui::MouseButton::Right, Default::default());
    cx.run_until_parked();

    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().project.selection()),
        Some(1)
    );
    assert!(ui.debug_bounds("detail-error").unwrap().top() >= inspector.top());
    ui.simulate_keystrokes("escape");
    click(&mut ui, "sweep-1");
    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().project.selection()),
        Some(0)
    );
}

#[test]
fn double_clicking_an_angle_selects_the_value_for_replacement() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    click(&mut ui, "position-notes");
    click(&mut ui, "horizontal");
    ui.simulate_keystrokes("1 5 enter");

    let position = ui.debug_bounds("horizontal").unwrap().center();
    click(&mut ui, "horizontal");
    second_click(&mut ui, position);
    ui.simulate_keystrokes("3 0 enter");

    cx.read(|cx| {
        let details = window.read(cx).unwrap().project.sweep(0).details;
        assert_eq!(details.position.horizontal_degrees, Some(30.));
    });
}

#[test]
fn typing_after_tab_and_shift_tab_edits_fields_without_starting_capture() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    click(&mut ui, "position-notes");
    click(&mut ui, "speaker");

    ui.simulate_keystrokes("l tab c e n t e r shift-tab r shift-tab");
    assert!(ui.debug_bounds("detail-editor").is_none());
    ui.simulate_keystrokes("tab tab tab tab tab tab n tab");
    assert!(ui.debug_bounds("detail-editor").is_none());

    cx.read(|cx| {
        let project = &window.read(cx).unwrap().project;
        assert!(!project.busy());
        let details = project.sweep(0).details;
        assert_eq!(details.position.name, "center");
        assert_eq!(details.speaker, "r");
        assert_eq!(details.notes, "n");
    });
}

#[test]
fn the_whole_position_header_toggles_the_fields_at_maximum_zoom() {
    for size in [shell::minimum_window_size(), shell::default_window_size()] {
        let (cx, window, mut ui) = setup();
        cx.simulate_window_resize(window.into(), size);
        cx.run_until_parked();
        click(&mut ui, "capture-sweep");
        finish_capture(&cx);
        set_maximum_zoom(&mut ui);

        let inspector = ui.debug_bounds("pane-inspector").unwrap();
        let header = ui.debug_bounds("position-notes").unwrap();
        let captured = ui.debug_bounds("Captured").unwrap();
        assert!(header.left() <= captured.left() && header.right() <= inspector.right());
        assert!(header.bottom() <= inspector.bottom());
        ui.simulate_click(
            gpui::point(captured.left(), header.center().y),
            Default::default(),
        );

        let notes = ui.debug_bounds("notes").unwrap();
        assert!(ui.debug_bounds("Captured").unwrap().top() >= notes.bottom());
        assert_eq!(ui.debug_bounds("position-notes").unwrap(), header);
        ui.simulate_click(
            gpui::point(header.right() - px(3.), header.center().y),
            Default::default(),
        );
        assert!(ui.debug_bounds("speaker").is_none());
        assert_eq!(ui.debug_bounds("Captured").unwrap(), captured);
    }
}

#[test]
fn the_position_header_keeps_keyboard_focus_when_toggled() {
    for size in [shell::minimum_window_size(), shell::default_window_size()] {
        let (cx, window, mut ui) = setup();
        cx.simulate_window_resize(window.into(), size);
        cx.run_until_parked();
        click(&mut ui, "capture-sweep");
        finish_capture(&cx);
        click(&mut ui, "position-notes");
        click(&mut ui, "speaker");

        ui.simulate_keystrokes("l shift-tab enter");
        ui.simulate_event(gpui::KeyUpEvent {
            keystroke: gpui::Keystroke::parse("enter").unwrap(),
        });
        assert!(ui.debug_bounds("speaker").is_none());
        press_space(&mut ui);
        assert!(ui.debug_bounds("speaker").is_some());
        ui.simulate_keystrokes("tab r enter");

        cx.read(|cx| {
            let project = &window.read(cx).unwrap().project;
            assert_eq!(project.sweep(0).details.speaker, "r");
        });
    }
}

#[test]
fn double_clicking_wrapped_text_replaces_only_the_original_field() {
    for size in [shell::minimum_window_size(), shell::default_window_size()] {
        let speaker = "Left loudspeaker with a replacement high frequency driver";
        let notes = "Left loudspeaker with a replacement high frequency driver \
                     and grille removed from the cabinet";
        for (field, text, expected) in
            [("speaker", speaker, ("c", "")), ("notes", notes, ("", "c"))]
        {
            let (cx, window, mut ui) = setup();
            cx.simulate_window_resize(window.into(), size);
            cx.run_until_parked();
            click(&mut ui, "capture-sweep");
            finish_capture(&cx);
            click(&mut ui, "position-notes");
            click(&mut ui, "position-name");
            ui.simulate_input("Front row");
            ui.simulate_keystrokes("enter");
            click(&mut ui, field);
            ui.simulate_input(text);
            ui.simulate_keystrokes("enter");

            let saved = ui.debug_bounds(field).unwrap();
            let single_line = ui.debug_bounds("input").unwrap().size.height;
            assert!(
                saved.size.height > single_line,
                "{field} did not wrap at {size:?}"
            );

            click(&mut ui, field);
            second_click(&mut ui, saved.center());
            ui.simulate_keystrokes("c enter");

            cx.read(|cx| {
                let project = &window.read(cx).unwrap().project;
                assert!(!project.busy(), "{field} lost focus at {size:?}");
                let details = project.sweep(0).details;
                assert_eq!(details.position.name, "Front row");
                assert_eq!((details.speaker.as_str(), details.notes.as_str()), expected);
            });
        }
    }
}

#[test]
fn resuming_an_edit_reveals_the_field_after_scrolling_away() {
    for size in [shell::minimum_window_size(), shell::default_window_size()] {
        let (cx, window, mut ui) = setup();
        cx.simulate_window_resize(window.into(), size);
        cx.run_until_parked();
        click(&mut ui, "capture-sweep");
        finish_capture(&cx);
        click(&mut ui, "position-notes");
        click(&mut ui, "speaker");
        ui.simulate_input("Left");
        ui.simulate_keystrokes("enter");
        click(&mut ui, "speaker");
        let inspector = ui.debug_bounds("pane-inspector").unwrap();

        for key in ["backspace", "ctrl-z", "left", "r"] {
            scroll_project(&cx, &mut ui, inspector.center(), -300.);
            assert!(ui.debug_bounds("detail-editor").unwrap().bottom() < inspector.top());
            ui.simulate_keystrokes(key);
            cx.run_until_parked();

            let editor = ui.debug_bounds("detail-editor").unwrap();
            assert!(
                editor.top() >= inspector.top() + px(audio_toolkit_tiling::TILE_HEADER_HEIGHT),
                "{key} left {editor:?} outside {inspector:?}"
            );
            assert!(editor.bottom() <= inspector.bottom());
        }

        ui.simulate_keystrokes("enter");
        cx.read(|cx| {
            let details = window.read(cx).unwrap().project.sweep(0).details;
            assert_eq!(details.speaker, "rLeft");
        });
    }
}

#[test]
fn returning_to_the_app_resumes_notes_without_triggering_capture() {
    let (cx, window, mut ui) = setup();
    ui.update(|window, _| window.activate_window());
    cx.run_until_parked();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    click(&mut ui, "position-notes");
    click(&mut ui, "notes");
    ui.simulate_keystrokes("a");

    ui.deactivate_window();
    ui.update(|window, _| window.activate_window());
    cx.run_until_parked();
    ui.simulate_keystrokes("b c enter");

    cx.read(|cx| {
        let project = &window.read(cx).unwrap().project;
        assert!(!project.busy());
        assert_eq!(project.sweep(0).details.notes, "abc");
    });
}

#[test]
fn holding_tab_in_either_direction_stops_on_the_next_field() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    click(&mut ui, "position-notes");

    for (field, key, value) in [
        ("position-name", "tab", "3 0 enter"),
        ("distance", "shift-tab", "1 5 enter"),
    ] {
        click(&mut ui, field);
        ui.simulate_keystrokes(key);
        ui.simulate_event(KeyDownEvent {
            keystroke: gpui::Keystroke::parse(key).unwrap(),
            is_held: true,
            prefer_character_input: false,
        });
        ui.simulate_keystrokes(value);
    }

    cx.read(|cx| {
        let position = &window.read(cx).unwrap().project.sweep(0).details.position;
        assert_eq!(position.horizontal_degrees, Some(30.));
        assert_eq!(position.vertical_degrees, Some(15.));
    });
}

#[test]
fn dragging_the_inspector_scrollbar_keeps_notes_open() {
    for size in [shell::minimum_window_size(), shell::default_window_size()] {
        let (cx, window, mut ui) = setup();
        cx.simulate_window_resize(window.into(), size);
        cx.run_until_parked();
        click(&mut ui, "capture-sweep");
        finish_capture(&cx);
        click(&mut ui, "position-notes");
        ui.update(|window, _| window.activate_window());
        cx.run_until_parked();
        click(&mut ui, "notes");
        ui.simulate_keystrokes("a");
        let inspector = ui.debug_bounds("pane-inspector").unwrap();
        let top = ui.debug_bounds("Captured").unwrap().top();

        let start = gpui::point(inspector.right() - px(4.), inspector.top() + px(36.));
        history::drag(&mut ui, start, start + gpui::point(px(0.), px(20.)));
        cx.run_until_parked();
        assert!(ui.debug_bounds("Captured").unwrap().top() < top);
        ui.simulate_keystrokes("b c enter");

        cx.read(|cx| {
            let project = &window.read(cx).unwrap().project;
            assert!(!project.busy());
            assert_eq!(project.sweep(0).details.notes, "abc");
        });
    }
}

#[test]
fn resizing_to_minimum_keeps_the_rejected_distance_and_error_visible() {
    let (cx, window, mut ui) = setup();
    cx.simulate_window_resize(window.into(), shell::default_window_size());
    cx.run_until_parked();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    set_maximum_zoom(&mut ui);
    click(&mut ui, "position-notes");
    click(&mut ui, "distance");
    ui.simulate_keystrokes("- 1 enter");
    assert!(ui.debug_bounds("detail-error").is_some());

    cx.simulate_window_resize(window.into(), shell::minimum_window_size());
    cx.run_until_parked();

    assert_distance_error_visible(&mut ui);
}

#[test]
fn zooming_in_another_window_keeps_the_rejected_distance_visible() {
    let (cx, _, mut ui) = setup();
    let mut other = windows::second_window(&cx, &mut ui);
    ui.update(|window, _| window.activate_window());
    cx.run_until_parked();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    click(&mut ui, "position-notes");
    click(&mut ui, "distance");
    ui.simulate_keystrokes("- 1 enter");
    assert!(ui.debug_bounds("detail-error").is_some());

    other.update(|window, _| window.activate_window());
    cx.run_until_parked();
    set_maximum_zoom(&mut other);
    ui.update(|window, _| window.activate_window());
    cx.run_until_parked();

    assert_distance_error_visible(&mut ui);
}

fn assert_distance_error_visible(ui: &mut VisualTestContext) {
    let inspector = ui.debug_bounds("pane-inspector").unwrap();
    let editor = ui.debug_bounds("detail-editor").unwrap();
    let error = ui.debug_bounds("detail-error").unwrap();
    assert!(editor.top() >= inspector.top() + px(audio_toolkit_tiling::TILE_HEADER_HEIGHT));
    assert!(
        error.top() >= editor.bottom() && error.bottom() <= inspector.bottom(),
        "{editor:?} and {error:?} outside {inspector:?}"
    );
}

#[test]
fn collapsing_keeps_an_invalid_edit_visible_until_corrected() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    click(&mut ui, "position-notes");
    click(&mut ui, "distance");
    ui.simulate_keystrokes("- 1 enter");

    click(&mut ui, "position-notes");
    assert!(ui.debug_bounds("detail-error").is_some());
    ui.simulate_keystrokes("ctrl-a 2");
    click(&mut ui, "position-notes");

    assert!(ui.debug_bounds("speaker").is_none());
    cx.read(|cx| {
        let project = &window.read(cx).unwrap().project;
        assert_eq!(project.sweep(0).details.position.distance_m, Some(2.));
    });
}

#[test]
fn clicking_another_field_keeps_a_rejected_edit_open_for_correction() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    click(&mut ui, "position-notes");
    click(&mut ui, "horizontal");
    ui.simulate_keystrokes("1 x enter");

    click(&mut ui, "vertical");
    assert!(ui.debug_bounds("detail-error").is_some());
    ui.simulate_keystrokes("backspace 5 enter");

    cx.read(|cx| {
        let position = &window.read(cx).unwrap().project.sweep(0).details.position;
        assert_eq!(position.horizontal_degrees, Some(15.));
        assert_eq!(position.vertical_degrees, None);
    });
}

#[test]
fn blur_discards_a_rejected_edit_if_the_sweep_has_already_been_removed() {
    let (mut cx, window, mut ui) = setup();
    ui.update(|window, _| window.activate_window());
    cx.run_until_parked();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    click(&mut ui, "position-notes");
    click(&mut ui, "distance");
    ui.simulate_keystrokes("- 1 enter");
    assert!(ui.debug_bounds("detail-error").is_some());

    // Simulate removal before the pending blur callback runs.
    window
        .update(&mut cx, |view, window, cx| {
            view.project.delete_selection(None);
            window.focus(&view.focus, cx);
            cx.notify();
        })
        .unwrap();
    cx.run_until_parked();

    cx.read(|cx| {
        let workspace = window.read(cx).unwrap();
        assert!(workspace.details.editing.is_none());
        assert!(workspace.project.sweeps().is_empty());
    });
}

#[test]
fn correcting_an_error_in_a_short_inspector_keeps_the_input_still() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    click(&mut ui, "position-notes");
    click(&mut ui, "actions-inspector");
    click(&mut ui, "Duplicate below");
    set_maximum_zoom(&mut ui);
    let tile = ui.debug_bounds("pane-inspector").unwrap();
    let divider = gpui::point(tile.center().x, tile.top() - px(GUTTER * 1.5 / 2.));
    history::drag(&mut ui, divider, gpui::point(divider.x, tile.bottom()));
    cx.run_until_parked();
    let tile = ui.debug_bounds("pane-inspector").unwrap();
    let top = tile.top() + px(audio_toolkit_tiling::TILE_HEADER_HEIGHT * 1.5);
    let distance = ui.debug_bounds("distance").unwrap();
    scroll_project(
        &cx,
        &mut ui,
        tile.center(),
        (tile.bottom() - distance.bottom()).into(),
    );
    click(&mut ui, "distance");
    ui.simulate_keystrokes("x enter");
    assert!(ui.debug_bounds("detail-error").is_some());

    let editor = ui.debug_bounds("detail-editor").unwrap();
    for key in ["backspace", "1", ".", "5"] {
        ui.simulate_keystrokes(key);
        let current = ui.debug_bounds("detail-editor").unwrap();
        assert_eq!(current, editor);
        assert!(current.top() >= top && current.bottom() <= tile.bottom());
        let error = ui.debug_bounds("detail-error").unwrap();
        assert!(error.top() >= current.bottom() && error.bottom() <= tile.bottom());
    }

    ui.simulate_keystrokes("enter");
    cx.read(|cx| {
        let details = window.read(cx).unwrap().project.sweep(0).details;
        assert_eq!(details.position.distance_m, Some(1.5));
    });
}
