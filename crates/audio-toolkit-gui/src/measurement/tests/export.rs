use super::*;
use std::fs;

#[test]
fn exports_the_selected_sweep_from_both_menus_regardless_of_plot_settings() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("woofer.frd");
    let (cx, window, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    select_44_1_khz(&cx, &mut ui);
    click(&mut ui, "audio-device");
    click(&mut ui, "device");
    click(&mut ui, "device-option-1");
    ui.simulate_keystrokes("escape");
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    click(&mut ui, "sweep-2");
    ui.simulate_keystrokes("f2 a x i s enter");
    click(&mut ui, "sweep-2");
    ui.simulate_keystrokes("shift-f10");

    click(&mut ui, "Export FRD…");
    click(&mut ui, "sweep-1");
    cx.simulate_new_path_selection(|_| Some(path.clone()));
    // Request another export before the executor runs the first write.
    ui.dispatch_action(project::ExportFrd);
    cx.run_until_parked();
    assert!(!cx.did_prompt_for_new_path());

    let original = fs::read_to_string(&path).unwrap();
    assert!(original.starts_with("* Measurement: #2 axis\n"));
    let first = original
        .lines()
        .find(|line| !line.starts_with('*'))
        .unwrap();
    // The first swept bin at 44.1 kHz is bin 238 of a 524288-point FFT.
    let mut fields = first.split('\t');
    assert_eq!(fields.next(), Some("20.019150"));
    let gain: f64 = fields.next().unwrap().parse().unwrap();
    let phase: f64 = fields.next().unwrap().parse().unwrap();
    assert!(gain.abs() < 0.00001);
    // The fake loopback adds 10 ms of delay, or -3.6 degrees per Hz.
    assert!((phase + 3.6 * 20.019150).abs() < 0.00001);

    cx.simulate_window_resize(window.into(), shell::default_window_size());
    cx.run_until_parked();
    click(&mut ui, "range");
    ui.simulate_keystrokes("end enter");
    click(&mut ui, "duration");
    ui.simulate_keystrokes("end enter");
    click(&mut ui, "sweep-2");
    click(&mut ui, "eye-2");
    click(&mut ui, "Measurements");
    click(&mut ui, "actions-project");
    click(&mut ui, "Close tile");
    click(&mut ui, "project-menu");
    click(&mut ui, "Export selected FRD…");
    let second = dir.path().join("hidden.frd");
    cx.simulate_new_path_selection(|_| Some(second.clone()));
    cx.run_until_parked();

    assert_eq!(fs::read_to_string(second).unwrap(), original);
}

#[test]
fn cancel_is_silent_and_a_failed_save_identifies_the_destination() {
    let dir = tempfile::tempdir().unwrap();
    let destination = dir.path().join("blocked.frd");
    fs::create_dir(&destination).unwrap();
    let entries = || {
        fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect::<std::collections::BTreeSet<_>>()
    };
    let original = entries();
    let (cx, _, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);

    click(&mut ui, "project-menu");
    click(&mut ui, "Export selected FRD…");
    cx.simulate_new_path_selection(|_| None);
    cx.run_until_parked();
    assert!(cx.pending_prompt().is_none());

    click(&mut ui, "project-menu");
    click(&mut ui, "Export selected FRD…");
    cx.simulate_new_path_selection(|_| Some(destination.clone()));
    cx.run_until_parked();

    let (message, detail) = cx.pending_prompt().unwrap();
    assert_eq!(message, "Could not export FRD");
    assert!(detail.contains("blocked.frd"), "{detail}");
    cx.simulate_prompt_answer("OK");
    cx.run_until_parked();
    assert!(cx.pending_prompt().is_none());
    assert!(destination.is_dir());
    assert_eq!(entries(), original);
}

#[test]
fn keyboard_dismisses_an_export_error_without_native_dialogs() {
    let dir = tempfile::tempdir().unwrap();
    let (cx, _, mut ui) = setup();
    ui.update(|_, cx| audio_toolkit_ui::install_alerts(cx));
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);

    for key in ["enter", "escape"] {
        click(&mut ui, "project-menu");
        click(&mut ui, "Export selected FRD…");
        cx.simulate_new_path_selection(|_| Some(dir.path().to_owned()));
        cx.run_until_parked();
        assert!(ui.update(|window, _| window.has_active_prompt()));

        ui.simulate_keystrokes(key);
        ui.simulate_event(gpui::KeyUpEvent {
            keystroke: gpui::Keystroke::parse(key).unwrap(),
        });

        assert!(!ui.update(|window, _| window.has_active_prompt()), "{key}");
    }
}

#[test]
fn replacement_waits_if_a_sweep_starts_while_checking_the_destination() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("woofer.frd");
    fs::write(&path, "original").unwrap();
    let (cx, _, mut ui) = setup();
    ui.update(|_, cx| audio_toolkit_ui::install_alerts(cx));
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    click(&mut ui, "project-menu");
    click(&mut ui, "Export selected FRD…");

    cx.simulate_new_path_selection(|_| Some(path.clone()));
    ui.simulate_keystrokes("c");
    cx.run_until_parked();

    assert!(ui.debug_bounds("stop-sweep").is_some());
    assert!(!ui.update(|window, _| window.has_active_prompt()));
    click(&mut ui, "stop-sweep");
    finish_capture(&cx);
    assert!(ui.update(|window, _| window.has_active_prompt()));
    ui.simulate_keystrokes("escape");
    assert_eq!(fs::read(path).unwrap(), b"original");
}

#[test]
fn keyboard_replacement_defaults_to_cancel_without_native_dialogs() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("woofer.frd");
    fs::write(&path, "original").unwrap();
    let (cx, _, mut ui) = setup();
    ui.update(|_, cx| audio_toolkit_ui::install_alerts(cx));
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);

    for keys in ["enter", "tab escape", "tab enter"] {
        click(&mut ui, "project-menu");
        click(&mut ui, "Export selected FRD…");
        cx.simulate_new_path_selection(|_| Some(path.clone()));
        cx.run_until_parked();
        assert!(fs::read_to_string(&path).unwrap() == "original");
        assert!(ui.update(|window, _| window.has_active_prompt()));

        ui.simulate_keystrokes(keys);
        if keys.ends_with("enter") {
            ui.simulate_event(gpui::KeyUpEvent {
                keystroke: gpui::Keystroke::parse("enter").unwrap(),
            });
        }
        cx.run_until_parked();

        assert!(!ui.update(|window, _| window.has_active_prompt()), "{keys}");
    }

    assert!(fs::read_to_string(path)
        .unwrap()
        .starts_with("* Measurement: Sweep 1\n"));
}

#[test]
fn export_requires_one_analyzed_sweep_and_an_idle_workspace() {
    let (cx, _, mut ui) = setup();
    let unavailable = |ui: &mut VisualTestContext| {
        click(ui, "project-menu");
        assert!(ui.debug_bounds("Export selected FRD…").is_none());
        ui.simulate_keystrokes("escape");
        ui.dispatch_action(project::ExportFrd);
        assert!(!cx.did_prompt_for_new_path());
    };
    unavailable(&mut ui);
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    click(&mut ui, "capture-sweep");
    unavailable(&mut ui);
    finish_capture(&cx);

    click(&mut ui, "sweep-2");
    ui.simulate_keystrokes("shift-up shift-f10");
    assert!(ui.debug_bounds("Delete sweeps").is_some());
    assert!(ui.debug_bounds("Export FRD…").is_none());
    ui.simulate_keystrokes("escape");
    unavailable(&mut ui);

    click(&mut ui, "tail");
    ui.simulate_keystrokes("home enter");
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    assert!(ui.debug_bounds("analysis-error").is_some());
    unavailable(&mut ui);
}

#[test]
fn quitting_does_not_wait_for_an_unanswered_save_dialog() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    click(&mut ui, "project-menu");
    click(&mut ui, "Export selected FRD…");
    assert!(cx.did_prompt_for_new_path());

    cx.quit();

    assert!(cx.read(|cx| window.read(cx).is_err()));
}

#[test]
fn quitting_immediately_after_choosing_a_destination_finishes_the_export() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("loopback.frd");
    let (cx, _, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    click(&mut ui, "project-menu");
    click(&mut ui, "Export selected FRD…");

    cx.simulate_new_path_selection(|_| Some(path.clone()));
    // Quit before the executor gets another turn to write the response.
    cx.quit();

    let response = fs::read_to_string(path).unwrap();
    assert!(response.starts_with("* Measurement: Sweep 1\n"));
    assert!(response.lines().last().unwrap().starts_with("19999."));
}

#[test]
fn replacing_the_path_returned_by_the_save_panel_requires_confirmation() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Woofer.frd");
    let (cx, _, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);

    for answer in ["Cancel", "Replace"] {
        click(&mut ui, "project-menu");
        click(&mut ui, "Export selected FRD…");
        cx.simulate_new_path_selection(|_| Some(path.clone()));
        if answer == "Cancel" {
            // Another process saves after the chooser closes but before our worker runs.
            fs::write(&path, "original").unwrap();
        }
        cx.run_until_parked();

        assert!(fs::read_to_string(&path).unwrap() == "original");
        let (_, detail) = cx.pending_prompt().unwrap();
        assert!(detail.contains(path.to_str().unwrap()), "{detail}");
        cx.simulate_prompt_answer(answer);
        if answer == "Replace" {
            cx.quit();
        } else {
            cx.run_until_parked();
        }
    }

    assert!(fs::read_to_string(path)
        .unwrap()
        .starts_with("* Measurement: Sweep 1\n"));
}

#[cfg(unix)]
#[test]
fn export_respects_the_umask_for_new_files_and_keeps_existing_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("shared.frd");
    let ordinary = dir.path().join("ordinary");
    fs::write(&ordinary, "").unwrap();
    let permissions =
        |path: &std::path::Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    let (cx, _, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    let mut export = || {
        click(&mut ui, "project-menu");
        click(&mut ui, "Export selected FRD…");
        cx.simulate_new_path_selection(|_| Some(path.clone()));
        cx.run_until_parked();
    };

    export();
    assert_eq!(permissions(&path), permissions(&ordinary));

    fs::write(&path, "old response").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o660)).unwrap();
    export();
    cx.simulate_prompt_answer("Replace");
    cx.run_until_parked();

    assert_eq!(permissions(&path), 0o660);
    assert!(fs::read_to_string(path)
        .unwrap()
        .starts_with("* Measurement: Sweep 1\n"));
}
