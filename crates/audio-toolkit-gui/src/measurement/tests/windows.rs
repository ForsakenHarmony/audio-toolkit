use super::*;

fn second_window(cx: &TestAppContext, first: &mut VisualTestContext) -> VisualTestContext {
    let original = cx.windows()[0];
    click(first, "project-menu");
    click(first, "New window");
    cx.run_until_parked();

    assert_eq!(cx.windows().len(), 2);
    let other = cx.windows().into_iter().find(|id| *id != original).unwrap();
    VisualTestContext::from_window(other, cx)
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
    first.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-w"
    } else {
        "ctrl-w"
    });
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
    devices::start_delayed_rescan(&mut cx, owner);

    second.update(|window, _| window.activate_window());
    devices::select_hardware(&cx, &mut second);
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
    click(&mut second, "actions-capture");
    click(&mut second, "Close tile");

    first.simulate_keystrokes("c");
    assert!(second.debug_bounds("Untitled 1 is using audio.").is_some());

    click(&mut first, "project-menu");
    click(&mut first, "New project…");
    first.simulate_keystrokes("l a b enter");
    assert!(second.debug_bounds("lab is using audio.").is_some());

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
    assert!(second.debug_bounds("lab is using audio.").is_some());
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
