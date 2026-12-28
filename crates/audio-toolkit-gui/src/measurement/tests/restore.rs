use super::*;
use audio_toolkit_project::{AudioRouting, ProjectData, RoutedChannel};

fn project_with_missing_interface() -> ProjectData {
    let endpoint = |channel| RoutedChannel {
        device_id: "missing-42".into(),
        device_name: "Studio interface".into(),
        channel,
    };
    let mut data = ProjectData::default();
    data.routing = Some(AudioRouting {
        host: "CoreAudio".into(),
        input: endpoint(1),
        output: endpoint(2),
        rate_hz: 44_100,
    });
    data
}

#[test]
fn offline_project_keeps_its_route_until_the_user_applies_a_valid_replacement() {
    for size in [shell::minimum_window_size(), shell::default_window_size()] {
        let mut cx = TestAppContext::single();
        let mut data = project_with_missing_interface();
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
        let window = cx.open_window(size, |window, cx| {
            MeasurementWorkspace::from_project(window, cx, data)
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
    }
}

#[test]
fn rescan_invalidates_a_replacement_without_overwriting_new_project_defaults() {
    let (mut cx, _, mut first) = setup();
    select_project_rate(&cx, &mut first, "project-rate-option-3");
    let size = shell::minimum_window_size();
    let window = cx.open_window(size, |window, cx| {
        MeasurementWorkspace::from_project(window, cx, project_with_missing_interface())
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

#[test]
fn choosing_manual_setup_does_not_activate_a_suggested_hardware_route() {
    let mut cx = TestAppContext::single();
    let mut data = project_with_missing_interface();
    let saved = data.routing.as_mut().unwrap();
    for channel in [&mut saved.input, &mut saved.output] {
        channel.device_id = "usb-42".into();
        channel.device_name = "USB".into();
    }
    let window = cx.open_window(shell::minimum_window_size(), |window, cx| {
        MeasurementWorkspace::from_project(window, cx, data)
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
        "restore-routing",
    ] {
        click(&mut second, id);
    }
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
