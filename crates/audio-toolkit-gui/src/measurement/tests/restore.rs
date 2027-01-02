use super::*;
use audio_toolkit_project::{AudioRouting, ProjectData, ProjectFile, RoutedChannel, SaveOutcome};

fn project_with_missing_interface() -> ProjectData {
    let endpoint = |channel| RoutedChannel {
        device_id: "missing-42".into(),
        device_name: "Studio interface".into(),
        channel,
    };
    let mut data = ProjectData::default();
    data.set_routing(Some(AudioRouting {
        host: "CoreAudio".into(),
        input: Some(endpoint(1)),
        output: Some(endpoint(2)),
        rate_hz: 44_100,
    }))
    .unwrap();
    data
}

fn add_analyzed_sweep(data: &mut ProjectData) -> audio_toolkit_project::MeasurementId {
    let recording = Project::default()
        .start(&[])
        .unwrap()
        .run(|_| {})
        .ok()
        .unwrap();
    let id = data.add_recording(audio_toolkit_project::Recording::Sweep(recording));
    let original = data
        .add_sweep(id, audio_toolkit_analysis::SweepAnalysis::new(0))
        .unwrap();
    data.finish(data.analysis(original).unwrap().run()).unwrap();
    original
}

fn reopen(data: &ProjectData) -> ProjectData {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("offline");
    let mut file = ProjectFile::new(&path).unwrap();
    assert_eq!(
        file.save(&data.snapshot(), || false).outcome,
        SaveOutcome::Saved
    );
    ProjectFile::open(&path).unwrap().0
}

#[test]
fn opening_restored_notes_preserves_line_breaks_and_sweep_details() {
    use audio_toolkit_project::{MeasurementDetails, MeasurementPosition};

    let mut cx = TestAppContext::single();
    let mut data = ProjectData::default();
    let saved = [
        ("Left", "On axis", Some(0.), "Grille off\r\nOn stand\n"),
        ("Right", "Seat A", None, "  Grille on  "),
    ]
    .map(|(speaker, name, horizontal_degrees, notes)| {
        let id = add_analyzed_sweep(&mut data);
        let captured = data.captured_at(data.sweep(id).unwrap().recording).unwrap();
        let details = MeasurementDetails {
            speaker: speaker.into(),
            notes: notes.into(),
            position: MeasurementPosition {
                name: name.into(),
                horizontal_degrees,
                ..Default::default()
            },
        };
        data.set_details(id, details.clone()).unwrap();
        (id, captured, details)
    });
    let data = reopen(&data);
    let window = cx.open_window(shell::minimum_window_size(), |window, cx| {
        MeasurementWorkspace::from_project(window, cx, Some(data))
    });
    let mut ui = VisualTestContext::from_window(window.into(), &cx);
    cx.run_until_parked();

    click(&mut ui, "sweep-1");
    click(&mut ui, "position-notes");
    click(&mut ui, "notes");
    assert!(ui.debug_bounds("detail-editor").is_some());
    click(&mut ui, "sweep-2");
    click(&mut ui, "notes");
    ui.simulate_keystrokes("enter");

    cx.read(|cx| {
        let project = &window.read(cx).unwrap().project;
        for (id, captured, details) in saved {
            let item = project.sweep(id.0);
            assert_eq!(item.captured_at, captured);
            assert_eq!(item.details, &details);
        }
    });
}

#[test]
fn opening_without_routing_keeps_the_project_rate_and_skips_machine_defaults() {
    let mut cx = TestAppContext::single();
    let mut data = ProjectData::default();
    data.set_sample_rate(96_000).unwrap();

    let window = cx.open_window(shell::minimum_window_size(), |window, cx| {
        cx.default_global::<crate::audio_defaults::AudioDefaults>()
            .remember(project_with_missing_interface().routing().unwrap().clone());
        MeasurementWorkspace::from_project(window, cx, Some(data))
    });

    cx.read(|cx| {
        let project = &window.read(cx).unwrap().project;
        assert!(project.routing().is_none());
        assert_eq!(project.setup().rate_hz, 96_000);
    });
}

#[test]
fn offline_project_keeps_its_route_until_the_user_applies_a_valid_replacement() {
    for size in [shell::minimum_window_size(), shell::default_window_size()] {
        let mut cx = TestAppContext::single();
        let mut data = project_with_missing_interface();
        let original = add_analyzed_sweep(&mut data);
        let data = reopen(&data);
        let window = cx.open_window(size, |window, cx| {
            MeasurementWorkspace::from_project(window, cx, Some(data))
        });
        let mut ui = VisualTestContext::from_window(window.into(), &cx);
        ui.simulate_accessibility_activation();
        cx.run_until_parked();
        click(&mut ui, "sweep-1");
        assert!(ui.debug_bounds("48,000 Hz").is_some());
        click(&mut ui, "capture-sweep");
        ui.simulate_keystrokes("c");
        assert!(ui.debug_bounds("stop-sweep").is_none());
        click(&mut ui, "audio-device");
        cx.run_until_parked();
        let tree = ui.update(|window, _| window.debug_a11y_tree_json().unwrap());
        for text in [
            "Studio interface",
            "CoreAudio",
            "44.1 kHz",
            "Input 2",
            "Output 3",
        ] {
            assert!(tree.contains(text), "{text}");
        }
        click(&mut ui, "restore-routing");
        assert!(ui.debug_bounds("saved-routing").is_some());
        click(&mut ui, "shared-device");
        click(&mut ui, "shared-device-option-1");
        ui.simulate_keystrokes("escape");
        click(&mut ui, "capture-sweep");
        assert!(ui.debug_bounds("stop-sweep").is_none());
        click(&mut ui, "capture-audio-setup");
        assert!(ui.debug_bounds("restore-routing").unwrap().bottom() <= size.height);
        click(&mut ui, "restore-routing");
        assert!(ui.debug_bounds("saved-routing").is_none());
        ui.simulate_keystrokes("escape");
        assert!(ui.debug_bounds("stop-sweep").is_none());

        click(&mut ui, "capture-sweep");
        finish_capture(&cx);

        cx.read(|cx| {
            let project = &window.read(cx).unwrap().project;
            assert_eq!(project.sweeps().len(), 2);
            assert_eq!(project.sweep(original.0).recording.config().rate_hz, 48_000);
            let audio = project.measurement().unwrap().source();
            assert_eq!(audio.config().input_device, "usb-42");
            assert_eq!(audio.config().rate_hz, 44_100);
            assert_eq!(audio.inputs()[0].channel.index, 1);
            assert_eq!(audio.playback().output.index, 2);
        });

        let new = cx.open_window(size, MeasurementWorkspace::new);
        cx.run_until_parked();
        cx.read(|cx| {
            let setup = new.read(cx).unwrap().project.setup();
            assert_eq!(setup.rate_hz, 44_100);
            assert_eq!((setup.input, setup.output), (1, 2));
            assert_eq!(new.read(cx).unwrap().device_name(), "USB");
        });
    }
}

#[test]
fn rescan_invalidates_a_replacement_without_overwriting_new_project_defaults() {
    let (mut cx, _, mut first) = setup();
    select_project_rate(&cx, &mut first, "project-rate-option-3");
    let size = shell::minimum_window_size();
    let window = cx.open_window(size, |window, cx| {
        MeasurementWorkspace::from_project(window, cx, Some(project_with_missing_interface()))
    });
    let mut ui = VisualTestContext::from_window(window.into(), &cx);
    cx.run_until_parked();
    click(&mut ui, "audio-device");
    click(&mut ui, "shared-device");
    click(&mut ui, "shared-device-option-1");

    devices::start_delayed_rescan(&mut cx, window);
    click(&mut ui, "restore-routing");
    assert!(ui.debug_bounds("saved-routing").is_some());
    finish_capture(&cx);
    click(&mut ui, "restore-routing");

    assert!(ui.debug_bounds("saved-routing").is_some());
    assert!(ui.debug_bounds("shared-device").is_none());
    let other = cx.open_window(size, MeasurementWorkspace::new);
    let mut new = VisualTestContext::from_window(other.into(), &cx);
    click(&mut new, "capture-sweep");
    finish_capture(&cx);
    cx.read(|cx| {
        let project = &other.read(cx).unwrap().project;
        let audio = project.measurement().unwrap().source();
        assert_eq!(audio.config().host, "Fake audio");
        assert_eq!(audio.config().rate_hz, 96_000);
    });
}

fn project_with_connected_interface() -> ProjectData {
    let mut data = project_with_missing_interface();
    let mut saved = data.routing().unwrap().clone();
    for channel in [&mut saved.input, &mut saved.output].into_iter().flatten() {
        channel.device_id = "usb-42".into();
        channel.device_name = "USB".into();
    }
    data.set_routing(Some(saved)).unwrap();
    data
}

#[test]
fn choosing_manual_setup_does_not_activate_a_suggested_hardware_route() {
    let mut cx = TestAppContext::single();
    let data = project_with_connected_interface();
    let window = cx.open_window(shell::minimum_window_size(), |window, cx| {
        MeasurementWorkspace::from_project(window, cx, Some(data))
    });
    let mut ui = VisualTestContext::from_window(window.into(), &cx);
    cx.run_until_parked();

    click(&mut ui, "capture-sweep");
    assert!(ui.debug_bounds("stop-sweep").is_none());
    click(&mut ui, "audio-device");
    click(&mut ui, "manual-routing");
    ui.simulate_keystrokes("escape");
    click(&mut ui, "capture-sweep");

    assert!(ui.debug_bounds("stop-sweep").is_none());
    assert!(ui.debug_bounds("input").is_none());
}

#[test]
fn pipewire_defaults_keep_the_channels_but_require_fresh_matching_and_consent() {
    let (mut cx, _, mut first) = setup();
    click(&mut first, "audio-device");
    cx.run_until_parked();
    devices::select_pipewire(&mut first);
    first.simulate_keystrokes("escape");
    devices::select_test_cable(&mut first);
    click(&mut first, "audio-device");
    click(&mut first, "confirm-pipewire");
    first.simulate_keystrokes("escape");

    let window = cx.open_window(shell::minimum_window_size(), MeasurementWorkspace::new);
    let mut second = VisualTestContext::from_window(window.into(), &cx);
    cx.run_until_parked();
    click(&mut second, "audio-device");
    assert!(second.debug_bounds("saved-routing").is_some());
    for id in [
        "input-device",
        "input-device-option-1",
        "output-device",
        "output-device-option-1",
    ] {
        click(&mut second, id);
    }
    assert!(second.debug_bounds("pipewire-channels").is_none());
    click(&mut second, "restore-routing");
    assert!(second.debug_bounds("pipewire-channels").is_some());
    second.simulate_keystrokes("escape");
    click(&mut second, "capture-sweep");
    assert!(second.debug_bounds("stop-sweep").is_none());
    click(&mut second, "audio-device");
    click(&mut second, "confirm-pipewire");
    second.simulate_keystrokes("escape");
    click(&mut second, "capture-sweep");
    finish_capture(&cx);

    assert!(second.debug_bounds("Output 3 → Input 2").is_some());
    assert!(second.debug_bounds("pipewire-warning").is_some());
}

#[test]
fn declining_fake_routing_keeps_the_hardware_default_for_new_windows() {
    let (mut cx, _, mut first) = setup();
    devices::select_hardware(&cx, &mut first);
    devices::select_test_cable(&mut first);
    let mut data = ProjectData::default();
    let route = Setup {
        devices: crate::capture::Devices::Fake(1),
        output: 1,
        ..Setup::default()
    }
    .routing(&[]);
    data.set_routing(route).unwrap();
    let size = shell::minimum_window_size();
    let window = cx.open_window(size, |window, cx| {
        MeasurementWorkspace::from_project(window, cx, Some(data))
    });
    let mut ui = VisualTestContext::from_window(window.into(), &cx);
    click(&mut ui, "audio-device");
    cx.run_until_parked();
    click(&mut ui, "manual-routing");

    let new = cx.open_window(size, MeasurementWorkspace::new);
    cx.run_until_parked();

    cx.read(|cx| {
        let project = &new.read(cx).unwrap().project;
        let saved = project.routing().unwrap();
        assert_eq!(saved.host, "CoreAudio");
        assert_eq!(saved.rate_hz, 44_100);
        assert_eq!((project.setup().input, project.setup().output), (1, 2));
        let manual = window.read(cx).unwrap().project.setup();
        assert_eq!((manual.input, manual.output), (0, 0));
    });
}

#[test]
fn reconnecting_a_saved_interface_offers_its_channels_without_activating_them() {
    let mut cx = TestAppContext::single();
    let data = project_with_connected_interface();
    let window = cx.open_window(shell::minimum_window_size(), |window, cx| {
        MeasurementWorkspace::from_project(window, cx, Some(data))
    });
    let mut ui = VisualTestContext::from_window(window.into(), &cx);
    cx.run_until_parked();
    devices::start_delayed_rescan(&mut cx, window);
    finish_capture(&cx);
    click(&mut ui, "audio-device");
    assert!(ui.debug_bounds("shared-device").is_none());

    click(&mut ui, "rescan");
    cx.run_until_parked();

    assert!(ui.debug_bounds("saved-routing").is_some());
    click(&mut ui, "restore-routing");
    assert!(ui.debug_bounds("saved-routing").is_none());
    ui.simulate_keystrokes("escape");
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    assert!(ui.debug_bounds("Output 3 → Input 2").is_some());
}

#[test]
fn the_project_keeps_its_host_and_rate_before_devices_are_available() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "audio-device");
    cx.run_until_parked();
    for id in [
        "audio-host",
        "audio-host-option-1",
        "project-rate",
        "project-rate-option-3",
    ] {
        click(&mut ui, id);
    }

    cx.read(|cx| {
        let saved = window.read(cx).unwrap().project.routing().unwrap();
        assert_eq!(saved.host, "CoreAudio");
        assert_eq!(saved.rate_hz, 96_000);
    });
}

#[test]
fn an_unavailable_default_stays_inspectable_in_a_new_window() {
    let (mut cx, _, mut first) = setup();
    let saved = project_with_missing_interface().routing().unwrap().clone();
    first.update(|_, cx| {
        cx.default_global::<crate::audio_defaults::AudioDefaults>()
            .remember(saved.clone())
    });

    let new = cx.open_window(shell::minimum_window_size(), MeasurementWorkspace::new);
    let mut ui = VisualTestContext::from_window(new.into(), &cx);
    cx.run_until_parked();
    click(&mut ui, "capture-sweep");
    click(&mut ui, "audio-device");

    assert!(ui.debug_bounds("saved-routing").is_some());
    assert!(ui.debug_bounds("stop-sweep").is_none());
    cx.read(|cx| assert_eq!(new.read(cx).unwrap().project.routing(), Some(&saved)));
}

#[test]
fn changing_devices_cannot_substitute_a_supported_rate_for_an_unknown_saved_rate() {
    let mut cx = TestAppContext::single();
    let mut data = project_with_missing_interface();
    data.set_sample_rate(32_000).unwrap();
    let window = cx.open_window(shell::minimum_window_size(), |window, cx| {
        MeasurementWorkspace::from_project(window, cx, Some(data))
    });
    let mut ui = VisualTestContext::from_window(window.into(), &cx);
    ui.simulate_accessibility_activation();
    cx.run_until_parked();

    click(&mut ui, "audio-device");
    click(&mut ui, "shared-device");
    click(&mut ui, "shared-device-option-1");
    click(&mut ui, "restore-routing");

    assert!(ui.debug_bounds("saved-routing").is_some());
    let tree = ui.update(|window, _| window.debug_a11y_tree_json().unwrap());
    assert!(tree.contains("32000 Hz"));
    click(&mut ui, "manual-routing");
    click(&mut ui, "audio-host");
    click(&mut ui, "audio-host-option-0");
    ui.simulate_keystrokes("escape c");
    assert!(ui.debug_bounds("stop-sweep").is_none());
    cx.read(|cx| {
        let view = window.read(cx).unwrap();
        assert_eq!(view.project.routing().unwrap().rate_hz, 32_000);
        assert!(view.device_summary().contains("32000 Hz"));
    });

    select_project_rate(&cx, &mut ui, "project-rate-option-0");
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);

    assert!(ui.debug_bounds("48,000 Hz").is_some());
}

#[test]
fn changing_host_during_rescan_updates_only_the_project() {
    let (mut cx, window, mut ui) = setup();
    devices::select_hardware(&cx, &mut ui);
    click(&mut ui, "audio-device");
    devices::start_delayed_rescan(&mut cx, window);

    click(&mut ui, "audio-host");
    click(&mut ui, "audio-host-option-2");
    finish_capture(&cx);

    let new = cx.open_window(shell::minimum_window_size(), MeasurementWorkspace::new);
    cx.run_until_parked();
    cx.read(|cx| {
        let saved = window.read(cx).unwrap().project.routing().unwrap();
        assert_eq!(saved.host, "WASAPI");
        assert!(saved.input.is_none() && saved.output.is_none());
        let default = new.read(cx).unwrap().project.routing().unwrap();
        assert_eq!(default.host, "CoreAudio");
        assert_eq!(default.input.as_ref().unwrap().device_id, "usb-42");
    });
}

#[test]
fn choosing_fake_audio_during_review_sets_the_new_window_default() {
    let mut cx = TestAppContext::single();
    let size = shell::minimum_window_size();
    let window = cx.open_window(size, |window, cx| {
        MeasurementWorkspace::from_project(window, cx, Some(project_with_missing_interface()))
    });
    let mut ui = VisualTestContext::from_window(window.into(), &cx);
    ui.simulate_accessibility_activation();
    cx.run_until_parked();

    for id in [
        "audio-device",
        "audio-host",
        "audio-host-option-0",
        "device",
        "device-option-1",
    ] {
        click(&mut ui, id);
    }

    click(&mut ui, "restore-routing");
    assert!(ui.debug_bounds("saved-routing").is_some());
    let tree = ui.update(|window, _| window.debug_a11y_tree_json().unwrap());
    assert!(tree.contains("Choose devices that support the saved channels and rate."));

    click(&mut ui, "project-rate");
    click(&mut ui, "project-rate-option-3");
    click(&mut ui, "manual-routing");

    let new = cx.open_window(size, MeasurementWorkspace::new);
    cx.read(|cx| {
        for handle in [window, new] {
            let setup = handle.read(cx).unwrap().project.setup();
            assert_eq!(setup.rate_hz, 96_000);
            assert!(setup.devices == crate::capture::Devices::Fake(1));
        }
    });
}

#[test]
fn a_new_window_waits_for_discovery_before_requesting_a_match() {
    let (mut cx, _, mut first) = setup();
    devices::select_hardware(&cx, &mut first);
    click(&mut first, "capture-sweep");

    let new = cx.open_window(shell::minimum_window_size(), MeasurementWorkspace::new);
    let mut second = VisualTestContext::from_window(new.into(), &cx);
    click(&mut second, "audio-device");
    assert!(second.debug_bounds("device-scan-waiting").is_some());
    assert!(second.debug_bounds("saved-routing").is_none());

    finish_capture(&cx);
    assert!(second.debug_bounds("device-scan-waiting").is_none());
    second.simulate_keystrokes("escape");
    click(&mut second, "capture-sweep");
    assert!(second.debug_bounds("stop-sweep").is_some());
}

#[test]
fn a_stalled_driver_does_not_block_restoring_fake_audio() {
    let mut cx = TestAppContext::single();
    let mut data = ProjectData::default();
    let route = Setup {
        devices: crate::capture::Devices::Fake(1),
        input: 1,
        output: 1,
        rate_hz: 96_000,
        ..Setup::default()
    }
    .routing(&[]);
    data.set_routing(route).unwrap();
    let window = cx.open_window(shell::minimum_window_size(), |window, cx| {
        MeasurementWorkspace::from_project(window, cx, Some(data))
    });
    let mut ui = VisualTestContext::from_window(window.into(), &cx);
    window
        .update(&mut cx, |view, _, cx| {
            view.refresh(std::future::pending(), cx)
        })
        .unwrap();

    click(&mut ui, "audio-device");
    click(&mut ui, "restore-routing");
    assert!(ui.debug_bounds("saved-routing").is_none());
    ui.simulate_keystrokes("escape");
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);

    cx.read(|cx| {
        let audio = window
            .read(cx)
            .unwrap()
            .project
            .measurement()
            .unwrap()
            .source();
        assert_eq!(audio.config().input_device, "Loopback");
        assert_eq!(audio.config().rate_hz, 96_000);
        assert_eq!(audio.inputs()[0].channel.index, 1);
        assert_eq!(audio.playback().output.index, 1);
    });
}

#[test]
fn changing_rate_after_a_rescan_keeps_the_saved_endpoints_offline() {
    let (cx, window, mut ui) = setup();
    devices::select_hardware(&cx, &mut ui);
    devices::select_test_cable(&mut ui);
    let mut expected = cx.read(|cx| window.read(cx).unwrap().project.routing().unwrap().clone());
    click(&mut ui, "audio-device");
    click(&mut ui, "rescan");
    cx.run_until_parked();

    click(&mut ui, "project-rate");
    click(&mut ui, "project-rate-option-3");
    ui.simulate_keystrokes("escape");

    expected.rate_hz = 96_000;
    cx.read(|cx| {
        let project = &window.read(cx).unwrap().project;
        assert_eq!(project.routing(), Some(&expected));
    });
    assert!(ui.debug_bounds("input").is_none());
}

#[test]
fn opening_an_average_protects_its_sources_in_a_mixed_selection() {
    let mut cx = TestAppContext::single();
    let mut data = project_with_missing_interface();
    add_analyzed_sweep(&mut data);
    let first = add_analyzed_sweep(&mut data);
    let second = add_analyzed_sweep(&mut data);
    data.add_average(vec![first, second]).unwrap();
    let window = cx.open_window(shell::minimum_window_size(), |window, cx| {
        MeasurementWorkspace::from_project(window, cx, Some(data))
    });
    let mut ui = VisualTestContext::from_window(window.into(), &cx);
    cx.run_until_parked();

    click(&mut ui, "sweep-2");
    ui.simulate_keystrokes("shift-up delete");

    assert!(ui.debug_bounds("sweep-1").is_some());
    assert!(ui.debug_bounds("sweep-2").is_some());
    ui.simulate_keystrokes("shift-f10");
    assert!(ui.debug_bounds("Move to…").is_some());
    assert!(ui.debug_bounds("Delete sweeps").is_none());
    ui.simulate_keystrokes("escape");
    click(&mut ui, "sweep-1");
    ui.simulate_keystrokes("delete");
    assert!(ui.debug_bounds("sweep-1").is_none());
    assert!(ui.debug_bounds("sweep-2").is_some());
}

#[test]
fn a_rate_edit_before_discovery_keeps_the_new_window_on_its_default_device() {
    let (mut cx, _, mut first) = setup();
    devices::select_hardware(&cx, &mut first);
    click(&mut first, "output");
    click(&mut first, "output-option-2");
    click(&mut first, "capture-sweep");
    let size = shell::minimum_window_size();
    let new = cx.open_window(size, MeasurementWorkspace::new);
    let mut ui = VisualTestContext::from_window(new.into(), &cx);
    click(&mut ui, "audio-device");
    assert!(ui.debug_bounds("device-scan-waiting").is_some());

    click(&mut ui, "project-rate");
    click(&mut ui, "project-rate-option-1");
    finish_capture(&cx);

    assert!(ui.debug_bounds("saved-routing").is_none());
    ui.simulate_keystrokes("escape");
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    assert!(ui.debug_bounds("Output 3 → Input 1").is_some());
    assert!(ui.debug_bounds("44,100 Hz").is_some());
    let other = cx.open_window(size, MeasurementWorkspace::new);
    cx.run_until_parked();
    cx.read(|cx| {
        let view = other.read(cx).unwrap();
        assert_eq!(view.device_name(), "USB");
        assert_eq!(view.project.setup().rate_hz, 44_100);
    });
}

fn project_waiting_for_discovery() -> (
    TestAppContext,
    WindowHandle<MeasurementWorkspace>,
    VisualTestContext,
) {
    let (mut cx, _, mut first) = setup();
    devices::select_hardware(&cx, &mut first);
    click(&mut first, "capture-sweep");
    let window = cx.open_window(shell::minimum_window_size(), |window, cx| {
        MeasurementWorkspace::from_project(window, cx, Some(project_with_connected_interface()))
    });
    let mut ui = VisualTestContext::from_window(window.into(), &cx);
    click(&mut ui, "audio-device");
    assert!(ui.debug_bounds("device-scan-waiting").is_some());
    (cx, window, ui)
}

#[test]
fn a_rate_edit_before_discovery_keeps_a_saved_route_available_for_review() {
    let (cx, window, mut ui) = project_waiting_for_discovery();

    click(&mut ui, "project-rate");
    click(&mut ui, "project-rate-option-0");
    finish_capture(&cx);
    click(&mut ui, "restore-routing");

    assert!(ui.debug_bounds("saved-routing").is_some());
    cx.read(|cx| {
        let view = window.read(cx).unwrap();
        assert_eq!(view.device_name(), "USB");
        assert_eq!(view.project.setup().rate_hz, 48_000);
    });
    click(&mut ui, "project-rate");
    click(&mut ui, "project-rate-option-1");
    click(&mut ui, "restore-routing");
    assert!(ui.debug_bounds("saved-routing").is_none());
    ui.simulate_keystrokes("escape");
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    assert!(ui.debug_bounds("Output 3 → Input 2").is_some());
}

#[test]
fn switching_picker_layout_keeps_the_saved_channels_before_and_after_a_rescan() {
    for rescan in [false, true] {
        let (mut cx, window, mut ui) = setup();
        devices::select_hardware(&cx, &mut ui);
        devices::select_test_cable(&mut ui);
        let saved = cx.read(|cx| window.read(cx).unwrap().project.routing().unwrap().clone());
        click(&mut ui, "audio-device");
        if rescan {
            click(&mut ui, "rescan");
        }
        cx.run_until_parked();
        window
            .update(&mut cx, |view, _, cx| {
                let extra_input = view.audio.hosts[1].devices.remove(0);
                view.audio.hosts[0].devices.push(extra_input);
                cx.notify();
            })
            .unwrap();
        cx.run_until_parked();

        click(&mut ui, "separate");

        assert!(ui.debug_bounds("input-device").is_some());
        cx.read(|cx| assert_eq!(window.read(cx).unwrap().project.routing(), Some(&saved)));
        click(&mut ui, "separate");
        assert!(ui.debug_bounds("shared-device").is_some());
        cx.read(|cx| assert_eq!(window.read(cx).unwrap().project.routing(), Some(&saved)));
    }
}

#[test]
fn an_unsupported_fake_rate_keeps_the_host_but_blocks_capture() {
    let mut cx = TestAppContext::single();
    let mut data = ProjectData::default();
    let route = Setup {
        devices: crate::capture::Devices::Fake(1),
        rate_hz: 32_000,
        ..Setup::default()
    }
    .routing(&[]);
    data.set_routing(route).unwrap();
    let window = cx.open_window(shell::minimum_window_size(), |window, cx| {
        MeasurementWorkspace::from_project(window, cx, Some(data))
    });
    let mut ui = VisualTestContext::from_window(window.into(), &cx);
    click(&mut ui, "audio-device");
    cx.run_until_parked();

    click(&mut ui, "restore-routing");
    assert!(ui.debug_bounds("saved-routing").is_some());
    assert!(ui.debug_bounds("device").is_some());
    cx.read(|cx| assert_eq!(window.read(cx).unwrap().device_name(), "Loopback"));
    click(&mut ui, "manual-routing");
    assert!(ui.debug_bounds("device").is_some());
    ui.simulate_keystrokes("escape c");
    assert!(ui.debug_bounds("stop-sweep").is_none());

    select_44_1_khz(&cx, &mut ui);
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    assert!(ui.debug_bounds("44,100 Hz").is_some());
}

#[test]
fn manual_setup_keeps_only_the_host_and_rate_regardless_of_scan_timing() {
    for before_scan in [true, false] {
        let (cx, window, mut ui) = project_waiting_for_discovery();
        if !before_scan {
            finish_capture(&cx);
        }

        click(&mut ui, "manual-routing");
        if before_scan {
            finish_capture(&cx);
        }

        cx.read(|cx| {
            let route = window.read(cx).unwrap().project.routing().unwrap();
            assert_eq!(route.host, "CoreAudio");
            assert_eq!(route.rate_hz, 44_100);
            assert!(route.input.is_none() && route.output.is_none());
        });
        assert!(ui.debug_bounds("shared-device").is_some());
        ui.simulate_keystrokes("escape");
        click(&mut ui, "capture-sweep");
        assert!(ui.debug_bounds("stop-sweep").is_none());
    }
}

#[test]
fn incomplete_and_unknown_fake_routes_keep_the_host_and_need_a_choice() {
    for replacement in [None, Some("device-option-0"), Some("device-option-1")] {
        let mut cx = TestAppContext::single();
        let mut data = project_with_missing_interface();
        let mut route = data.routing().unwrap().clone();
        route.host = "Fake audio".into();
        route.output.as_mut().unwrap().channel = 1;
        if replacement.is_none() {
            route.input = None;
        }
        data.set_routing(Some(route)).unwrap();
        let window = cx.open_window(shell::minimum_window_size(), |window, cx| {
            MeasurementWorkspace::from_project(window, cx, Some(data))
        });
        let mut ui = VisualTestContext::from_window(window.into(), &cx);
        click(&mut ui, "audio-device");
        cx.run_until_parked();

        assert!(ui.debug_bounds("device").is_some());
        click(&mut ui, "restore-routing");
        assert!(ui.debug_bounds("saved-routing").is_some());
        if let Some(device) = replacement {
            click(&mut ui, "device");
            click(&mut ui, device);
            click(&mut ui, "restore-routing");
        } else {
            click(&mut ui, "manual-routing");
            assert!(ui.debug_bounds("device").is_some());
        }

        assert!(ui.debug_bounds("saved-routing").is_none());
        ui.simulate_keystrokes("escape");
        assert!(ui.debug_bounds("stop-sweep").is_none());
        click(&mut ui, "capture-sweep");
        finish_capture(&cx);
        let channels = if replacement.is_none() {
            "Output 1 → Input 1"
        } else {
            "Output 2 → Input 2"
        };
        assert!(ui.debug_bounds(channels).is_some());
    }
}

#[test]
fn opening_and_undoing_a_deletion_preserve_project_measurement_order() {
    let mut cx = TestAppContext::single();
    let mut data = project_with_missing_interface();
    let first = add_analyzed_sweep(&mut data);
    let second = add_analyzed_sweep(&mut data);
    let average = data.add_average(vec![first, second]).unwrap();
    let last = add_analyzed_sweep(&mut data);
    data.move_to(average, 1).unwrap();
    data.move_to(last, 0).unwrap();
    let window = cx.open_window(shell::minimum_window_size(), |window, cx| {
        MeasurementWorkspace::from_project(window, cx, Some(data))
    });
    let mut ui = VisualTestContext::from_window(window.into(), &cx);
    cx.run_until_parked();
    let order = || {
        cx.read(|cx| {
            window
                .read(cx)
                .unwrap()
                .project
                .sweeps()
                .iter()
                .map(|s| s.id)
                .collect::<Vec<_>>()
        })
    };

    assert_eq!(order(), [last.0, first.0, second.0]);
    click(&mut ui, "sweep-4");
    ui.simulate_keystrokes("down");
    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().project.selection()),
        Some(first.0)
    );
    ui.simulate_keystrokes("up delete");
    assert_eq!(order(), [first.0, second.0]);

    ui.dispatch_action(shell::Undo);

    assert_eq!(order(), [last.0, first.0, second.0]);
    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().project.selection()),
        Some(last.0)
    );
}
