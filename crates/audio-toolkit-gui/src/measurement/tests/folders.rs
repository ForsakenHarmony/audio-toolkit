use super::*;
use crate::capture::FolderId;

#[test]
fn keyboard_groups_renames_hides_and_restores_sweeps_in_both_project_tiles() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    select_44_1_khz(&cx, &mut ui);
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    click(&mut ui, "actions-project");
    click(&mut ui, "Duplicate to right");

    click(&mut ui, "sweep-2");
    ui.simulate_keystrokes("f2 a x i s enter");
    let id = ui.debug_bounds("#2").unwrap();
    ui.simulate_mouse_move(id.center(), None, Default::default());
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    assert!(ui.debug_bounds("sweep-name-details").is_some());

    ui.simulate_keystrokes("shift-up m end enter");
    assert!(ui.debug_bounds("project-editor").is_some());
    ui.simulate_keystrokes("l e f t enter");

    cx.read(|cx| {
        let p = &window.read(cx).unwrap().project;
        assert_eq!(p.label(1), "#2 axis");
        assert_eq!(p.folders().len(), 2);
        assert!(p.sweeps().iter().all(|s| s.folder == p.folders()[1].id));
    });
    click(&mut ui, "sweep-2");
    ui.simulate_keystrokes("shift-up");
    press_space(&mut ui);
    assert!(ui.debug_bounds("magnitude").is_none());
    assert!(ui.debug_bounds("48,000 Hz").is_some());

    ui.simulate_keystrokes("backspace");
    assert!(ui.debug_bounds("sweep-1").is_none());
    assert!(ui.debug_bounds("sweep-2").is_none());
    ui.dispatch_action(shell::Undo);
    assert!(ui.debug_bounds("sweep-1").is_some());
    assert!(ui.debug_bounds("sweep-2").is_some());
    assert!(ui.debug_bounds("magnitude").is_none());
    ui.dispatch_action(shell::Redo);
    assert!(ui.debug_bounds("sweep-1").is_none());
}

fn right_click(ui: &mut VisualTestContext, selector: &'static str) {
    let pos = ui.debug_bounds(selector).unwrap().center();
    ui.simulate_mouse_down(pos, gpui::MouseButton::Right, Default::default());
    ui.simulate_mouse_up(pos, gpui::MouseButton::Right, Default::default());
}

pub(super) fn begin_drag(ui: &mut VisualTestContext, source: &'static str) {
    let start = ui.debug_bounds(source).unwrap().center();
    ui.simulate_mouse_down(start, gpui::MouseButton::Left, Default::default());
    ui.simulate_mouse_move(
        start + gpui::point(px(10.), px(0.)),
        gpui::MouseButton::Left,
        Default::default(),
    );
}

pub(super) fn drag_to(ui: &mut VisualTestContext, source: &'static str, target: &'static str) {
    begin_drag(ui, source);
    let end = ui
        .debug_bounds(target)
        .unwrap_or_else(|| panic!("missing {target}"))
        .center();
    ui.simulate_mouse_move(end, gpui::MouseButton::Left, Default::default());
    ui.simulate_mouse_up(end, gpui::MouseButton::Left, Default::default());
}

#[test]
fn capture_reopens_measurements_and_moving_a_failed_sweep_preserves_retry() {
    let (mut cx, window, mut ui) = setup();
    let original = window
        .update(&mut cx, |this, _, cx| {
            cx.notify();
            this.project.capture_with_analysis_failure()
        })
        .unwrap();
    cx.run_until_parked();
    select_44_1_khz(&cx, &mut ui);
    assert!(ui.debug_bounds("drop-new-folder").is_none());

    drag_to(&mut ui, "sweep-1", "drop-new-folder");
    assert!(ui.debug_bounds("project-editor").is_some());
    ui.simulate_keystrokes("n e a r enter");
    assert!(ui.debug_bounds("near").is_some());
    assert!(ui.debug_bounds("drop-new-folder").is_none());
    click(&mut ui, "Measurements");
    click(&mut ui, "sweep-1");
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);

    assert!(ui.debug_bounds("sweep-2").unwrap().top() < ui.debug_bounds("near").unwrap().top());
    cx.read(|cx| {
        let p = &window.read(cx).unwrap().project;
        assert_eq!(p.selected().unwrap().folder, FolderId::DEFAULT);
        assert_eq!(p.selection(), Some(1));
    });

    right_click(&mut ui, "sweep-1");
    click(&mut ui, "Move to…");
    click(&mut ui, "move-folder-0");
    assert!(ui.debug_bounds("sweep-1").unwrap().top() < ui.debug_bounds("near").unwrap().top());

    drag_to(&mut ui, "sweep-1", "near");
    assert!(ui.debug_bounds("rate-mismatch-1").is_some());
    click(&mut ui, "retry-analysis");
    cx.run_until_parked();
    cx.read(|cx| {
        let p = &window.read(cx).unwrap().project;
        assert_eq!(p.folder(p.sweep(0).folder).name, "near");
        assert_eq!(p.sweep(1).folder, FolderId::DEFAULT);
        assert!(std::sync::Arc::ptr_eq(
            &original,
            p.measurement().unwrap().source()
        ));
        assert_eq!(p.sweep(1).recording.config().rate_hz, 44100);
    });
    right_click(&mut ui, "near");
    click(&mut ui, "Remove folder…");
    click(&mut ui, "Remove and keep sweeps in Measurements");
    assert!(ui.debug_bounds("near").is_none());
    assert!(ui.debug_bounds("sweep-1").is_some());
    assert!(ui.debug_bounds("sweep-2").is_some());
    ui.dispatch_action(shell::Undo);
    assert!(ui.debug_bounds("near").is_some());
}

#[test]
fn deleting_the_last_sweep_keeps_keyboard_undo_available() {
    let (cx, _, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    click(&mut ui, "sweep-1");
    ui.simulate_keystrokes("delete");
    assert!(ui.debug_bounds("sweep-1").is_none());

    ui.simulate_keystrokes("secondary-z");
    assert!(ui.debug_bounds("sweep-1").is_some());
}

#[test]
fn renaming_a_focused_folder_does_not_redirect_capture_from_measurements() {
    let (cx, window, mut ui) = setup();
    right_click(&mut ui, "pane-project");
    click(&mut ui, "New folder…");
    ui.simulate_keystrokes("f a r enter");
    assert!(ui.debug_bounds("capture-folder").is_none());
    right_click(&mut ui, "far");
    assert!(ui.debug_bounds("Rename…").is_some());
    assert!(ui.debug_bounds("Capture here").is_none());
    ui.simulate_keystrokes("escape f2 s e a t enter");
    assert!(ui.debug_bounds("seat").is_some());

    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    cx.read(|cx| {
        let p = &window.read(cx).unwrap().project;
        assert_eq!(p.selected().unwrap().folder, FolderId::DEFAULT);
    });
}

#[test]
fn dragging_multiple_rows_keeps_the_selection_together_and_escape_cancels() {
    let (cx, window, mut ui) = setup();
    for _ in 0..2 {
        click(&mut ui, "capture-sweep");
        finish_capture(&cx);
    }
    click(&mut ui, "sweep-1");
    ui.simulate_keystrokes("secondary-a");
    drag_to(&mut ui, "sweep-2", "drop-new-folder");
    ui.simulate_keystrokes("escape");
    assert!(ui.debug_bounds("project-editor").is_none());
    cx.read(|cx| assert_eq!(window.read(cx).unwrap().project.folders().len(), 1));
    drag_to(&mut ui, "sweep-1", "drop-new-folder");
    ui.simulate_keystrokes("s i d e enter");
    cx.read(|cx| {
        let p = &window.read(cx).unwrap().project;
        assert_eq!(p.selected_ids(), &[0, 1]);
        assert!(p.sweeps().iter().all(|s| p.folder(s.folder).name == "side"));
    });
}

#[test]
fn undo_follows_project_and_layout_edits_and_a_new_edit_discards_redo() {
    let (cx, _, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    let full = ui.debug_bounds("pane-magnitude").unwrap().size;
    click(&mut ui, "actions-magnitude");
    click(&mut ui, "Duplicate to right");
    click(&mut ui, "sweep-1");
    ui.simulate_keystrokes("delete");

    ui.dispatch_action(shell::Undo);
    assert!(ui.debug_bounds("sweep-1").is_some());
    assert_ne!(ui.debug_bounds("pane-magnitude").unwrap().size, full);
    ui.dispatch_action(shell::Undo);
    assert_eq!(ui.debug_bounds("pane-magnitude").unwrap().size, full);

    click(&mut ui, "sweep-1");
    ui.simulate_keystrokes("f2 a enter");
    ui.dispatch_action(shell::Redo);
    assert_eq!(ui.debug_bounds("pane-magnitude").unwrap().size, full);
    assert!(ui.debug_bounds("sweep-1").is_some());
}

#[test]
fn switching_layouts_cannot_replay_a_discarded_sweep_deletion() {
    let (cx, _, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    click(&mut ui, "add-layout");
    ui.simulate_keystrokes("enter");
    click(&mut ui, "sweep-1");
    ui.simulate_keystrokes("delete secondary-z");
    assert!(ui.debug_bounds("sweep-1").is_some());

    click(&mut ui, "actions-magnitude");
    click(&mut ui, "Duplicate to right");
    click(&mut ui, "layout-0");
    ui.dispatch_action(shell::Redo);

    assert!(ui.debug_bounds("sweep-1").is_some());
}

fn fill_project(cx: &mut TestAppContext, window: WindowHandle<MeasurementWorkspace>) {
    window
        .update(cx, |this, _, cx| {
            for i in 0..10 {
                this.project
                    .create_folder(&format!("seat{i}"), &[])
                    .unwrap();
            }
            cx.notify();
        })
        .unwrap();
    cx.run_until_parked();
}

#[test]
fn capture_reveals_a_sweep_even_when_it_replaces_the_focused_folders_row() {
    let (mut cx, window, mut ui) = setup();
    fill_project(&mut cx, window);
    click(&mut ui, "seat0");
    let row = ui.debug_bounds("seat0").unwrap();
    scroll_project(&cx, &mut ui, row.center(), -200.);
    assert!(ui.debug_bounds("seat0").unwrap().top() < row.top());

    click(&mut ui, "capture-sweep");
    finish_capture(&cx);

    let sweep = ui.debug_bounds("sweep-1").unwrap();
    assert!(sweep.top() >= row.top() - row.size.height);
    assert!(sweep.bottom() <= ui.debug_bounds("solo").unwrap().top());
}

#[test]
fn duplicate_folder_name_keeps_the_pending_move_open_for_correction() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    right_click(&mut ui, "Measurements");
    click(&mut ui, "New folder…");
    ui.simulate_keystrokes("f a r enter");

    drag_to(&mut ui, "sweep-1", "drop-new-folder");
    ui.simulate_keystrokes("f a r enter");
    assert!(ui.debug_bounds("project-editor").is_some());
    assert!(ui.debug_bounds("folder-name-error").is_some());

    click(&mut ui, "Measurements");
    assert!(ui.debug_bounds("folder-name-error").is_some());
    for target in ["project-editor", "Measurements"] {
        right_click(&mut ui, target);
        assert!(ui.debug_bounds("folder-name-error").is_some());
        assert!(ui.debug_bounds("New folder…").is_none());
    }

    ui.simulate_keystrokes("secondary-a n e a r enter");
    cx.read(|cx| {
        let p = &window.read(cx).unwrap().project;
        assert_eq!(p.folder(p.sweep(0).folder).name, "near");
    });
}

#[test]
fn the_menu_and_space_hide_a_mixed_selection_then_show_all_selected_traces() {
    let (cx, _, mut ui) = setup();
    for _ in 0..2 {
        click(&mut ui, "capture-sweep");
        finish_capture(&cx);
    }
    click(&mut ui, "eye-1");
    click(&mut ui, "sweep-2");
    ui.simulate_keystrokes("shift-up");
    right_click(&mut ui, "sweep-2");
    assert!(ui.debug_bounds("Rename…").is_none());
    assert!(ui.debug_bounds("Delete sweeps").is_some());

    click(&mut ui, "Hide traces");
    assert!(ui.debug_bounds("magnitude").is_none());
    press_space(&mut ui);
    assert!(ui.debug_bounds("magnitude-sweep-1").is_some());
    assert!(ui.debug_bounds("magnitude-sweep-2").is_some());
}

#[test]
fn long_names_stay_inside_the_project_tile_while_editing() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    click(&mut ui, "sweep-1");
    ui.simulate_keystrokes("f2");
    ui.simulate_input(&"w".repeat(56));

    for (width, height) in [(1000., 610.), (1440., 900.)] {
        cx.simulate_window_resize(window.into(), size(px(width), px(height)));
        cx.run_until_parked();
        let tile = ui.debug_bounds("pane-project").unwrap();
        let editor = ui.debug_bounds("project-editor").unwrap();
        assert!(
            editor.right() <= tile.right(),
            "{editor:?} exceeds {tile:?}"
        );
    }
    ui.simulate_keystrokes("end x enter");
    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().project.label(0)),
        format!("#1 {}x", "w".repeat(56))
    );
}

#[test]
fn collapsing_an_unrelated_folder_preserves_the_group_for_dragging() {
    let (cx, window, mut ui) = setup();
    for _ in 0..2 {
        click(&mut ui, "capture-sweep");
        finish_capture(&cx);
    }
    right_click(&mut ui, "Measurements");
    click(&mut ui, "New folder…");
    ui.simulate_keystrokes("n e a r enter");
    click(&mut ui, "sweep-2");
    ui.simulate_keystrokes("shift-up");

    click(&mut ui, "near");
    drag_to(&mut ui, "sweep-1", "near");

    cx.read(|cx| {
        let p = &window.read(cx).unwrap().project;
        assert!(p.sweeps().iter().all(|s| p.folder(s.folder).name == "near"));
    });
}

#[test]
fn retry_after_solo_reveals_the_new_trace_and_keyboard_navigation_preserves_visibility() {
    let (mut cx, window, mut ui) = setup();
    window
        .update(&mut cx, |this, _, cx| {
            this.project.capture_with_analysis_failure();
            cx.notify();
        })
        .unwrap();
    cx.run_until_parked();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    click(&mut ui, "solo");
    click(&mut ui, "sweep-2");
    ui.simulate_keystrokes("up");

    click(&mut ui, "retry-analysis");
    cx.run_until_parked();
    assert!(ui.debug_bounds("magnitude-sweep-1").is_some());
    assert!(ui.debug_bounds("impulse-sweep-1").is_some());

    click(&mut ui, "eye-1");
    ui.simulate_keystrokes("end home");
    assert!(ui.debug_bounds("impulse-sweep-1").is_none());
}

#[test]
fn keyboard_can_create_the_first_folder_before_capture() {
    let (_cx, _, mut ui) = setup();
    for _ in 0..40 {
        ui.simulate_keystrokes("tab shift-f10");
        if ui.debug_bounds("New folder…").is_some() {
            break;
        }
    }
    assert!(ui.debug_bounds("New folder…").is_some());

    ui.simulate_keystrokes("enter n e a r enter");

    assert!(ui.debug_bounds("near").is_some());
}

#[test]
fn keyboard_move_keeps_duplicate_name_feedback_in_view() {
    let (mut cx, window, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    fill_project(&mut cx, window);
    click(&mut ui, "sweep-1");

    ui.simulate_keystrokes("m end enter s e a t 0 enter");

    let error = ui.debug_bounds("folder-name-error").unwrap();
    assert!(error.bottom() <= ui.debug_bounds("solo").unwrap().top());
    assert!(
        ui.debug_bounds("project-editor").unwrap().top()
            >= ui.debug_bounds("peak-heading").unwrap().bottom()
    );
}
