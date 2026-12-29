use super::*;

pub(super) fn second_window(
    cx: &TestAppContext,
    first: &mut VisualTestContext,
) -> VisualTestContext {
    let original = cx.windows()[0];
    click(first, "project-menu");
    click(first, "New window");
    cx.run_until_parked();

    assert_eq!(cx.windows().len(), 2);
    let other = cx.windows().into_iter().find(|id| *id != original).unwrap();
    VisualTestContext::from_window(other, cx)
}

fn close_window(ui: &mut VisualTestContext) {
    ui.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-w"
    } else {
        "ctrl-w"
    });
}

#[test]
fn projects_share_one_export_even_if_the_owner_closes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("first.frd");
    let (cx, owner, mut first) = setup();
    let mut second = second_window(&cx, &mut first);
    click(&mut first, "capture-sweep");
    finish_capture(&cx);
    click(&mut second, "capture-sweep");
    finish_capture(&cx);
    click(&mut first, "project-menu");
    click(&mut first, "Export selected FRD…");

    click(&mut second, "project-menu");
    assert!(second.debug_bounds("Export selected FRD…").is_none());
    second.simulate_keystrokes("escape");
    cx.simulate_new_path_selection(|_| Some(path.clone()));
    close_window(&mut first);
    cx.run_until_parked();

    assert!(cx.read(|cx| owner.read(cx).is_err()));
    assert!(std::fs::read_to_string(path)
        .unwrap()
        .starts_with("* Measurement: Sweep 1\n"));
    click(&mut second, "project-menu");
    click(&mut second, "Export selected FRD…");
    assert!(cx.did_prompt_for_new_path());
    cx.simulate_new_path_selection(|_| None);
    cx.run_until_parked();
}

#[test]
fn failed_export_reports_the_destination_after_its_project_closes() {
    let dir = tempfile::tempdir().unwrap();
    let blocked = dir.path().join("blocked.frd");
    std::fs::create_dir(&blocked).unwrap();
    let (cx, _, mut first) = setup();
    let _second = second_window(&cx, &mut first);
    click(&mut first, "capture-sweep");
    finish_capture(&cx);
    click(&mut first, "project-menu");
    click(&mut first, "Export selected FRD…");

    cx.simulate_new_path_selection(|_| Some(blocked.clone()));
    close_window(&mut first);

    assert_eq!(cx.windows().len(), 1);
    let (message, detail) = cx.pending_prompt().unwrap();
    assert_eq!(message, "Could not export FRD");
    assert!(detail.contains("blocked.frd"), "{detail}");
    cx.simulate_prompt_answer("OK");
    cx.run_until_parked();
    assert!(cx.pending_prompt().is_none());
}

#[test]
fn closing_an_unanswered_replacement_releases_export_without_changing_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("woofer.frd");
    std::fs::write(&path, "original").unwrap();
    let (cx, _, mut first) = setup();
    let mut second = second_window(&cx, &mut first);
    for ui in [&mut first, &mut second] {
        click(ui, "capture-sweep");
        finish_capture(&cx);
    }
    click(&mut first, "project-menu");
    click(&mut first, "Export selected FRD…");
    cx.simulate_new_path_selection(|_| Some(path.clone()));
    cx.run_until_parked();
    assert_eq!(cx.pending_prompt().unwrap().0, "Replace the existing file?");

    close_window(&mut first);
    click(&mut second, "project-menu");

    assert_eq!(cx.windows().len(), 1);
    assert!(second.debug_bounds("Export selected FRD…").is_some());
    assert_eq!(std::fs::read_to_string(path).unwrap(), "original");
}

fn projects_with_export_error() -> (TestAppContext, VisualTestContext, VisualTestContext) {
    let dir = tempfile::tempdir().unwrap();
    let (cx, _, mut first) = setup();
    let mut second = second_window(&cx, &mut first);
    first.update(|_, cx| audio_toolkit_ui::install_alerts(cx));
    for ui in [&mut first, &mut second] {
        click(ui, "capture-sweep");
        finish_capture(&cx);
    }
    click(&mut first, "project-menu");
    click(&mut first, "Export selected FRD…");
    cx.simulate_new_path_selection(|_| Some(dir.path().to_owned()));
    cx.run_until_parked();
    assert!(first.update(|window, _| window.has_active_prompt()));

    second.update(|window, _| window.activate_window());
    (cx, first, second)
}

#[test]
fn transferred_export_error_preserves_an_unfinished_folder_edit() {
    let (cx, mut first, mut second) = projects_with_export_error();
    click(&mut second, "sweep-1");
    second.simulate_keystrokes("m end enter backspace enter");
    assert!(second.debug_bounds("folder-name-error").is_some());

    first.update(|window, _| window.remove_window());
    cx.run_until_parked();
    assert!(second.update(|window, _| window.has_active_prompt()));
    second.simulate_keystrokes("escape");

    assert!(!second.update(|window, _| window.has_active_prompt()));
    assert!(second.debug_bounds("folder-name-error").is_some());
    second.simulate_keystrokes("n e a r enter");
    assert!(second.debug_bounds("near").is_some());
}

#[test]
fn transferred_export_error_leaves_a_project_name_edit_in_progress() {
    let (cx, mut first, mut second) = projects_with_export_error();
    click(&mut second, "project-menu");
    click(&mut second, "New project…");
    second.simulate_keystrokes("l a");
    assert!(second.debug_bounds("name-editor").is_some());

    first.update(|window, _| window.remove_window());
    cx.run_until_parked();
    click(&mut second, "alert-dismiss");

    assert!(second.debug_bounds("name-editor").is_some());
    second.simulate_keystrokes("b enter");
    assert_eq!(
        second.window_title().unwrap(),
        "lab · Measurement · Audio Toolkit"
    );
}

#[test]
fn an_unacknowledged_export_error_follows_the_remaining_window() {
    let dir = tempfile::tempdir().unwrap();
    let (cx, mut first, mut second) = projects_with_export_error();
    second.dispatch_action(project::ExportFrd);
    assert!(!cx.did_prompt_for_new_path());
    click(&mut second, "capture-sweep");
    first.update(|window, _| window.remove_window());
    cx.run_until_parked();

    second.simulate_keystrokes("escape");
    assert!(second.debug_bounds("Stopping").is_some());
    assert!(!second.update(|window, _| window.has_active_prompt()));
    finish_capture(&cx);

    assert!(second.update(|window, _| window.has_active_prompt()));
    second.simulate_keystrokes("escape");
    assert!(!second.update(|window, _| window.has_active_prompt()));

    click(&mut second, "project-menu");
    click(&mut second, "Export selected FRD…");
    cx.simulate_new_path_selection(|_| Some(dir.path().to_owned()));
    cx.run_until_parked();
    assert!(second.update(|window, _| window.has_active_prompt()));
    second.simulate_keystrokes("escape");
}

#[test]
fn only_the_project_that_started_a_sweep_can_stop_it() {
    let (cx, _, mut first) = setup();
    let mut second = second_window(&cx, &mut first);

    click(&mut first, "capture-sweep");
    second.simulate_keystrokes("c");

    assert!(first.debug_bounds("stop-sweep").is_some());
    assert!(second.debug_bounds("stop-sweep").is_none());

    second.simulate_keystrokes("escape");
    assert!(first.debug_bounds("stop-sweep").is_some());
    click(&mut first, "stop-sweep");
    second.simulate_keystrokes("c");
    assert!(second.debug_bounds("stop-sweep").is_none());

    finish_capture(&cx);
    second.simulate_keystrokes("c");
    assert!(second.debug_bounds("stop-sweep").is_some());
}

#[test]
fn closing_the_owner_waits_for_cleanup_and_preserves_the_other_project() {
    let (cx, owner, mut first) = setup();
    let mut second = second_window(&cx, &mut first);
    select_44_1_khz(&cx, &mut second);
    click(&mut second, "capture-sweep");
    finish_capture(&cx);

    click(&mut first, "capture-sweep");
    close_window(&mut first);
    second.simulate_keystrokes("c");

    assert!(first.debug_bounds("stop-sweep").is_none());
    assert!(second.debug_bounds("stop-sweep").is_none());
    assert!(second.debug_bounds("44,100 Hz").is_some());

    finish_capture(&cx);
    assert!(cx.read(|cx| owner.read(cx).is_err()));
    assert!(second.debug_bounds("magnitude-sweep-1").is_some());
    click(&mut second, "capture-sweep");
    assert!(second.debug_bounds("stop-sweep").is_some());
}

#[test]
fn quit_closes_idle_windows_and_waits_for_the_recording_window() {
    let (cx, owner, mut first) = setup();
    let mut second = second_window(&cx, &mut first);
    click(&mut first, "capture-sweep");
    click(&mut second, "project-menu");

    second.simulate_keystrokes("cmd-q");
    cx.run_until_parked();

    assert_eq!(cx.windows(), vec![owner.into()]);
    assert!(first.debug_bounds("Stopping").is_some());
    finish_capture(&cx);
    assert!(cx.windows().is_empty());
}

#[test]
fn failed_capture_releases_audio_without_copying_the_error_to_another_window() {
    for fault in [
        crate::capture::FakeInput::SetupFailure,
        crate::capture::FakeInput::StreamFailure,
    ] {
        let (mut cx, owner, mut first) = setup();
        let mut second = second_window(&cx, &mut first);
        owner
            .update(&mut cx, |view, _, _| view.project.next_input = fault)
            .unwrap();

        click(&mut first, "capture-sweep");
        click(&mut second, "capture-sweep");
        finish_capture(&cx);

        assert!(first.debug_bounds("capture-error").is_some());
        assert!(second.debug_bounds("capture-error").is_none());
        assert!(second.debug_bounds("empty-measurement").is_some());
        click(&mut second, "capture-sweep");
        assert!(second.debug_bounds("stop-sweep").is_some());
    }
}

#[test]
fn a_late_scan_only_changes_the_project_that_started_it() {
    let (mut cx, owner, mut first) = setup();
    let mut second = second_window(&cx, &mut first);
    devices::select_hardware(&cx, &mut first);
    devices::select_hardware(&cx, &mut second);
    devices::start_delayed_rescan(&mut cx, owner);

    second.update(|window, _| window.activate_window());
    click(&mut second, "audio-device");
    click(&mut second, "rescan");
    second.simulate_keystrokes("escape");
    finish_capture(&cx);

    assert!(first.debug_bounds("input").is_none());
    assert!(second.debug_bounds("input").is_some());
}

#[test]
fn inspecting_another_project_does_not_redirect_the_recording_or_analysis() {
    let (cx, _, mut first) = setup();
    let mut second = second_window(&cx, &mut first);
    click(&mut second, "capture-sweep");
    finish_capture(&cx);
    select_44_1_khz(&cx, &mut second);
    click(&mut second, "capture-sweep");
    finish_capture(&cx);

    first.update(|window, _| window.activate_window());
    click(&mut first, "capture-sweep");
    second.update(|window, _| window.activate_window());
    click(&mut second, "sweep-1");
    click(&mut second, "eye-2");

    assert!(second.debug_bounds("48,000 Hz").is_some());
    assert!(first.debug_bounds("stop-sweep").is_some());
    finish_capture(&cx);

    assert!(first.debug_bounds("magnitude-sweep-1").is_some());
    assert!(second.debug_bounds("48,000 Hz").is_some());
    assert!(second.debug_bounds("magnitude-sweep-2").is_none());
    assert!(second.debug_bounds("sweep-3").is_none());
}

#[test]
fn the_footer_names_the_audio_owner_even_without_a_capture_panel() {
    let (mut cx, _, mut first) = setup();
    let other = cx.open_window(shell::minimum_window_size(), MeasurementWorkspace::new);
    let mut second = VisualTestContext::from_window(other.into(), &cx);
    second.simulate_accessibility_activation();
    click(&mut second, "actions-capture");
    click(&mut second, "Close tile");

    first.simulate_keystrokes("c");
    assert!(second.debug_bounds("Audio in use by Untitled 1").is_some());

    click(&mut first, "project-menu");
    click(&mut first, "New project…");
    first.simulate_keystrokes("l a b enter");
    assert!(second.debug_bounds("Audio in use by lab").is_some());
    let tree = second.update(|window, _| window.debug_a11y_tree_json().unwrap());
    assert!(tree.contains("Audio in use by lab"));

    finish_capture(&cx);
    assert!(second.debug_bounds("audio-owner").is_none());
}

#[test]
fn new_window_opens_one_empty_project_and_leaves_the_current_one_intact() {
    let (cx, _, mut first) = setup();
    click(&mut first, "project-menu");
    click(&mut first, "New project…");
    first.simulate_keystrokes("l a b enter");
    click(&mut first, "capture-sweep");

    let mut second = second_window(&cx, &mut first);

    assert_eq!(
        first.window_title().unwrap(),
        "lab · Measurement · Audio Toolkit"
    );
    assert_eq!(
        second.window_title().unwrap(),
        "Untitled 2 · Measurement · Audio Toolkit"
    );
    assert!(second.debug_bounds("Audio in use by lab").is_some());
    assert!(second.debug_bounds("empty-measurement").is_some());

    second.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-n"
    } else {
        "ctrl-n"
    });
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 3);
    finish_capture(&cx);
    assert!(first.debug_bounds("sweep-1").is_some());
    assert!(second.debug_bounds("sweep-1").is_none());
}

#[test]
fn dragging_a_sweep_cannot_move_a_matching_sweep_in_another_project() {
    let (cx, _, mut first) = setup();
    let mut second = second_window(&cx, &mut first);
    for ui in [&mut first, &mut second] {
        click(ui, "capture-sweep");
        finish_capture(&cx);
    }
    click(&mut second, "sweep-1");
    second.simulate_keystrokes("m end enter n e a r enter");
    click(&mut second, "sweep-1");
    let target = second.debug_bounds("Measurements").unwrap().center();

    folders::begin_drag(&mut first, "sweep-1");
    assert!(first.debug_bounds("drop-new-folder").is_some());
    second.simulate_mouse_move(target, gpui::MouseButton::Left, Default::default());
    second.simulate_mouse_up(target, gpui::MouseButton::Left, Default::default());

    assert!(first.debug_bounds("drop-new-folder").is_none());
    assert!(
        second.debug_bounds("near").unwrap().top() < second.debug_bounds("sweep-1").unwrap().top()
    );
}

#[test]
fn duplicate_names_still_identify_the_project_using_audio() {
    let (cx, _, mut first) = setup();
    let mut second = second_window(&cx, &mut first);
    for ui in [&mut first, &mut second] {
        click(ui, "project-menu");
        click(ui, "New project…");
        ui.simulate_keystrokes("l a b enter");
    }

    second.simulate_keystrokes("c");

    assert_ne!(first.window_title(), second.window_title());
    assert!(first.debug_bounds("Audio in use by lab (2)").is_some());
}

#[test]
fn closing_during_stream_teardown_holds_audio_until_the_recording_arrives() {
    let (mut cx, owner, mut first) = setup();
    let mut second = second_window(&cx, &mut first);
    let project = owner.root(&mut cx).unwrap();
    click(&mut first, "capture-sweep");

    crate::capture::on_fake_stream_close(move || {
        first.update(|window, cx| window.simulate_next_frame(cx));
        assert!(first.debug_bounds("Finishing").is_some());
        assert!(!first.simulate_close());
        second.simulate_keystrokes("c");
        assert!(second.debug_bounds("Audio in use by Untitled 1").is_some());
        assert!(second.debug_bounds("stop-sweep").is_none());
    });
    finish_capture(&cx);

    assert_eq!(cx.read(|cx| project.read(cx).project.sweeps().len()), 1);
    assert!(cx.read(|cx| owner.read(cx).is_err()));
    let mut remaining = VisualTestContext::from_window(cx.windows()[0], &cx);
    click(&mut remaining, "capture-sweep");
    assert!(remaining.debug_bounds("stop-sweep").is_some());
}

#[test]
fn escape_stops_the_local_sweep_during_a_drag_in_another_project() {
    let (cx, _, mut first) = setup();
    let mut second = second_window(&cx, &mut first);
    click(&mut first, "capture-sweep");
    finish_capture(&cx);
    click(&mut second, "capture-sweep");
    folders::begin_drag(&mut first, "sweep-1");

    second.simulate_keystrokes("escape");

    assert!(second.debug_bounds("Stopping").is_some());
    assert!(first.debug_bounds("drop-new-folder").is_some());
    close_window(&mut first);
    finish_capture(&cx);
    second.simulate_keystrokes("c");
    assert!(second.debug_bounds("stop-sweep").is_some());
}

#[test]
fn another_projects_scan_preserves_pipewire_confirmation() {
    let (mut cx, owner, mut first) = setup();
    let mut second = second_window(&cx, &mut first);
    click(&mut second, "audio-device");
    cx.run_until_parked();
    devices::select_pipewire(&mut second);
    click(&mut second, "confirm-pipewire");
    second.simulate_keystrokes("escape");
    assert!(second.debug_bounds("Experimental · PipeWire").is_some());

    devices::start_delayed_rescan(&mut cx, owner);
    cx.run_until_parked();
    click(&mut second, "capture-sweep");
    assert!(second.debug_bounds("stop-sweep").is_none());
    assert!(second.debug_bounds("Experimental · PipeWire").is_some());

    finish_capture(&cx);
    click(&mut second, "capture-sweep");
    assert!(second.debug_bounds("stop-sweep").is_some());
}

#[test]
fn hardware_capture_waits_for_a_scan_even_if_its_window_closes() {
    let (mut cx, owner, mut first) = setup();
    let mut second = second_window(&cx, &mut first);
    devices::select_hardware(&cx, &mut second);
    devices::start_delayed_rescan(&mut cx, owner);

    close_window(&mut first);
    click(&mut second, "capture-sweep");
    assert!(second.debug_bounds("stop-sweep").is_none());

    finish_capture(&cx);
    click(&mut second, "capture-sweep");
    assert!(second.debug_bounds("stop-sweep").is_some());
}

fn open_setup_while_hardware_is_busy(ui: &mut VisualTestContext) {
    click(ui, "audio-device");
    click(ui, "rescan");
    assert!(ui.debug_bounds("device-scan-waiting").is_some());
    click(ui, "audio-host");
    assert!(ui.debug_bounds("audio-host-option-1").is_none());
    ui.simulate_keystrokes("escape");
}

#[test]
fn initial_discovery_waits_for_another_projects_rescan() {
    let (mut cx, owner, mut first) = setup();
    let mut second = second_window(&cx, &mut first);
    second.simulate_accessibility_activation();
    devices::start_delayed_rescan(&mut cx, owner);

    open_setup_while_hardware_is_busy(&mut second);
    close_window(&mut first);
    assert!(second.debug_bounds("device-scan-waiting").is_some());
    let tree = second.update(|window, _| window.debug_a11y_tree_json().unwrap());
    assert!(tree.contains("Waiting to scan audio devices…"));
    click(&mut second, "project-rate");
    finish_capture(&cx);

    assert!(second.debug_bounds("device-scan-waiting").is_none());
    click(&mut second, "project-rate-option-1");
    click(&mut second, "audio-host");
    assert!(second.debug_bounds("audio-host-option-1").is_some());
    second.simulate_keystrokes("escape escape");
    click(&mut second, "capture-sweep");
    finish_capture(&cx);
    assert!(second.debug_bounds("44,100 Hz").is_some());
}

#[test]
fn both_waiting_windows_discover_devices_after_hardware_capture() {
    let (mut cx, _, mut first) = setup();
    let mut second = second_window(&cx, &mut first);
    let other = cx.open_window(shell::minimum_window_size(), MeasurementWorkspace::new);
    let mut third = VisualTestContext::from_window(other.into(), &cx);
    devices::select_hardware(&cx, &mut first);
    click(&mut first, "capture-sweep");

    open_setup_while_hardware_is_busy(&mut second);
    open_setup_while_hardware_is_busy(&mut third);
    finish_capture(&cx);

    for ui in [&mut second, &mut third] {
        click(ui, "audio-host");
        assert!(ui.debug_bounds("audio-host-option-1").is_some());
    }
}

#[test]
fn a_long_owner_label_leaves_room_for_the_local_capture_error() {
    let (mut cx, original, mut first) = setup();
    let mut second = second_window(&cx, &mut first);
    click(&mut first, "capture-sweep");
    finish_capture(&cx);
    set_maximum_zoom(&mut first);
    original
        .update(&mut cx, |view, _, _| {
            view.project.next_input = crate::capture::FakeInput::StreamFailure
        })
        .unwrap();
    first.simulate_keystrokes("c");
    finish_capture(&cx);
    let error = first.debug_bounds("capture-error").unwrap();
    click(&mut second, "project-menu");
    click(&mut second, "New project…");
    second.simulate_keystrokes(&format!("{}enter", "w ".repeat(40)));

    second.simulate_keystrokes("c");

    let owner = first.debug_bounds("audio-owner").unwrap();
    let current = first.debug_bounds("capture-error").unwrap();
    assert!(owner.right() < current.left());
    assert!(current.right() < first.debug_bounds("calibration").unwrap().left());
    assert_eq!(error.size.width, current.size.width);
}

#[test]
fn retry_stays_in_the_center_group_when_another_project_uses_audio() {
    let (mut cx, window, mut first) = setup();
    let mut second = second_window(&cx, &mut first);
    let size = shell::default_window_size();
    cx.simulate_window_resize(window.into(), size);
    window
        .update(&mut cx, |view, _, cx| {
            view.project.capture_with_analysis_failure();
            cx.notify();
        })
        .unwrap();
    cx.run_until_parked();
    click(&mut first, "actions-project");
    click(&mut first, "Close tile");

    second.simulate_keystrokes("c");

    let owner = first.debug_bounds("audio-owner").unwrap();
    let retry = first.debug_bounds("retry-analysis").unwrap();
    assert!((owner.left() + retry.right() - size.width).abs() <= px(1.));
}

#[test]
fn new_window_uses_the_last_valid_route_even_after_an_unsupported_edit() {
    let (cx, original, mut first) = setup();
    devices::select_hardware(&cx, &mut first);
    devices::select_test_cable(&mut first);
    select_project_rate(&cx, &mut first, "project-rate-option-3");

    cx.read(|cx| {
        let saved = original.read(cx).unwrap().project.routing().unwrap();
        assert_eq!(saved.host, "CoreAudio");
        assert_eq!(saved.rate_hz, 96_000);
    });
    let mut second = second_window(&cx, &mut first);
    assert!(second.debug_bounds("stop-sweep").is_none());
    click(&mut second, "capture-sweep");
    finish_capture(&cx);

    assert!(second.debug_bounds("44,100 Hz").is_some());
    assert!(second.debug_bounds("Output 3 → Input 2").is_some());
    assert!(second.debug_bounds("shortcut-C").is_none());
    assert!(first.debug_bounds("sweep-1").is_none());
}

#[test]
fn new_window_inherits_fake_device_rate_and_channels_without_a_capture() {
    let (cx, _, mut first) = setup();
    click(&mut first, "audio-device");
    for id in [
        "device",
        "device-option-1",
        "project-rate",
        "project-rate-option-1",
    ] {
        click(&mut first, id);
    }
    first.simulate_keystrokes("escape");
    click(&mut first, "output");
    click(&mut first, "output-option-1");

    let mut second = second_window(&cx, &mut first);
    click(&mut second, "capture-sweep");
    finish_capture(&cx);

    assert!(second.debug_bounds("44,100 Hz").is_some());
    assert!(second.debug_bounds("Output 2 → Input 1").is_some());
    assert!(second.debug_bounds("shortcut-C").is_some());
}
