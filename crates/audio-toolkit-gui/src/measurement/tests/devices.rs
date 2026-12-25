use super::*;
use crate::capture::{Devices, Hardware};

pub(super) fn select_test_cable(ui: &mut VisualTestContext) {
    click(ui, "capture-audio-setup");
    click(ui, "project-rate");
    click(ui, "project-rate-option-1");
    ui.simulate_keystrokes("escape");
    for id in ["input", "input-option-1", "output", "output-option-2"] {
        click(ui, id);
    }
}

pub(super) fn select_hardware(cx: &TestAppContext, ui: &mut VisualTestContext) {
    click(ui, "capture-audio-setup");
    cx.run_until_parked();
    click(ui, "audio-host");
    click(ui, "audio-host-option-1");
    click(ui, "shared-device");
    click(ui, "shared-device-option-1");
    ui.simulate_keystrokes("escape");
}

#[test]
fn switching_to_hardware_keeps_the_recorded_device_in_the_source_tooltip() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);

    select_44_1_khz(&cx, &mut ui);
    select_hardware(&cx, &mut ui);

    cx.read(|cx| {
        let view = window.read(cx).unwrap();
        let measurement = view.project.measurement().unwrap();
        assert_eq!(
            header::recorded_input(measurement),
            "Fake audio · Filtered return · Input 1"
        );
    });
}

#[test]
fn a_valid_hardware_route_needs_no_extra_status_row() {
    let (cx, _, mut ui) = setup();
    let height = ui.debug_bounds("capture-routing").unwrap().size.height;

    select_hardware(&cx, &mut ui);

    assert!(ui.debug_bounds("input").is_some());
    assert!(ui.debug_bounds("output").is_some());
    assert_eq!(
        ui.debug_bounds("capture-routing").unwrap().size.height,
        height
    );
}

#[test]
fn hardware_sweep_requires_a_click_and_uses_the_selected_channels_and_rate() {
    let (cx, window, mut ui) = setup();
    select_hardware(&cx, &mut ui);
    assert!(ui.debug_bounds("shortcut-C").is_none());

    ui.simulate_keystrokes("c");
    finish_capture(&cx);
    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().project.status()),
        "Idle"
    );

    select_test_cable(&mut ui);
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);

    cx.read(|cx| {
        let project = &window.read(cx).unwrap().project;
        assert_eq!(project.status(), "Complete");
        let measurement = project.measurement().unwrap();
        let recording = measurement.source();
        assert_eq!(recording.config().host, "CoreAudio");
        assert_eq!(recording.config().input_device, "usb-42");
        assert_eq!(recording.config().output_device, "usb-42");
        assert_eq!(recording.streams().input.rate_hz, 44_100);
        assert_eq!(recording.streams().output.channels, 4);
        assert_eq!(recording.inputs().len(), 1);
        assert_eq!(recording.inputs()[0].channel.index, 1);
        assert_eq!(recording.playback().output.index, 2);
        assert_eq!(recording.inputs()[0].samples.len(), 246_960);
        assert_eq!(recording.playback().samples.len(), 246_960);
        assert!((measurement.impulse_peak().unwrap().seconds - 0.01).abs() < 0.00003);
    });
    for id in [
        "sweep-1",
        "magnitude-sweep-1",
        "impulse-sweep-1",
        "Output 3 → Input 2",
    ] {
        assert!(ui.debug_bounds(id).is_some(), "missing {id}");
    }
    click(&mut ui, "capture-audio-setup");
    click(&mut ui, "audio-host");
    click(&mut ui, "audio-host-option-0");
    ui.simulate_keystrokes("escape");

    assert!(ui.debug_bounds("shortcut-C").is_some());
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    assert!(ui.debug_bounds("magnitude-sweep-2").is_some());
    cx.read(|cx| {
        let project = &window.read(cx).unwrap().project;
        assert_eq!(project.sweeps().len(), 2);
        let recording = project.measurement().unwrap().source();
        assert_eq!(recording.config().host, "Fake audio");
        assert_eq!(recording.config().rate_hz, 44_100);
    });
}

#[test]
fn settings_and_the_device_dropdown_share_the_project_rate() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "settings");
    assert!(ui.debug_bounds("settings-dialog").is_some());
    assert!(ui.debug_bounds("audio-host").is_none());
    click(&mut ui, "settings-audio");
    cx.run_until_parked();
    click(&mut ui, "project-rate");
    click(&mut ui, "project-rate-option-1");
    click(&mut ui, "settings-done");

    click(&mut ui, "audio-device");
    assert!(ui.debug_bounds("settings-dialog").is_none());
    let setup = ui.debug_bounds("audio-setup").unwrap();
    assert!(setup.top() >= ui.debug_bounds("audio-device").unwrap().bottom());
    click(&mut ui, "project-rate");
    ui.simulate_keystrokes("enter escape");
    assert!(ui.debug_bounds("audio-setup").is_none());
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);

    cx.read(|cx| {
        let project = &window.read(cx).unwrap().project;
        assert_eq!(
            project.measurement().unwrap().source().config().rate_hz,
            44_100
        );
    });
}

#[test]
fn title_bar_click_dismisses_audio_setup_and_its_nested_menu() {
    let (cx, _, mut ui) = setup();
    click(&mut ui, "audio-device");
    cx.run_until_parked();
    click(&mut ui, "audio-host");
    assert!(ui.debug_bounds("audio-host-option-1").is_some());

    click(&mut ui, "title-drag-space");

    assert!(ui.debug_bounds("audio-setup").is_none());
    assert!(ui.debug_bounds("audio-host-option-1").is_none());
}

#[test]
fn title_menu_triggers_still_toggle_and_switch_directly() {
    let (_, _, mut ui) = setup();
    click(&mut ui, "audio-device");

    click(&mut ui, "audio-device");

    assert!(ui.debug_bounds("audio-setup").is_none());

    click(&mut ui, "audio-device");
    click(&mut ui, "settings");

    assert!(ui.debug_bounds("audio-setup").is_none());
    assert!(ui.debug_bounds("settings-audio").is_some());
}

#[test]
fn long_device_names_leave_the_title_menu_arrow_visible() {
    let (mut cx, window, mut ui) = setup();
    select_hardware(&cx, &mut ui);

    window
        .update(&mut cx, |view, _, cx| {
            view.audio.hosts[0].devices[0].name = "USB interface ".repeat(20);
            cx.notify();
        })
        .unwrap();
    cx.run_until_parked();

    let device = ui.debug_bounds("audio-device").unwrap();
    let arrow = ui.debug_bounds("audio-device-arrow").unwrap();
    assert!(arrow.size.width > px(0.));
    assert!(arrow.right() <= device.right());
    assert!(device.right() <= ui.debug_bounds("settings").unwrap().left());
    click(&mut ui, "audio-device-arrow");
    assert!(ui.debug_bounds("audio-setup").is_some());
}

#[test]
fn host_options_paint_above_the_audio_setup_fields() {
    let (cx, _, mut ui) = setup();
    click(&mut ui, "audio-device");
    cx.run_until_parked();

    click(&mut ui, "audio-host");
    let option = ui.debug_bounds("audio-host-option-0").unwrap().center();
    assert!(ui.debug_bounds("project-rate").unwrap().contains(&option));

    // Hit testing alone can succeed even when a deferred parent paints over its child.
    let background = ui.update(|window, _| {
        let point = option.scale(window.scale_factor());
        window
            .painted_quads()
            .into_iter()
            .filter(|q| q.bounds.contains(&point) && q.content_mask.bounds.contains(&point))
            .max_by_key(|q| q.order)
            .and_then(|q| q.background.as_solid())
    });
    let selected = audio_toolkit_theme::THEME.colors.selected();
    assert_eq!(background, Some(gpui::rgb(selected).into()));
}

pub(super) fn select_separate_devices(cx: &TestAppContext, ui: &mut VisualTestContext) {
    click(ui, "audio-device");
    cx.run_until_parked();
    for id in [
        "audio-host",
        "audio-host-option-2",
        "input-device",
        "input-device-option-1",
        "output-device",
        "output-device-option-1",
    ] {
        click(ui, id);
    }
    ui.simulate_keystrokes("escape");
}

#[test]
fn unavailable_pair_keeps_both_channel_selectors() {
    let (cx, window, mut ui) = setup();

    select_separate_devices(&cx, &mut ui);
    for id in ["input", "input-option-1", "output", "output-option-1"] {
        click(&mut ui, id);
    }

    assert!(ui.debug_bounds("route-unavailable").is_some());
    let channels = cx.read(|cx| {
        let setup = window.read(cx).unwrap().project.setup();
        (setup.input, setup.output)
    });
    assert_eq!(channels, (1, 1));
}

#[test]
fn changing_rate_rechecks_the_chosen_channel_without_replacing_it() {
    let (cx, window, mut ui) = setup();

    select_hardware(&cx, &mut ui);
    click(&mut ui, "output");
    click(&mut ui, "output-option-8");
    click(&mut ui, "capture-audio-setup");
    click(&mut ui, "project-rate");
    click(&mut ui, "project-rate-option-1");
    ui.simulate_keystrokes("escape");

    assert!(ui.debug_bounds("route-unavailable").is_some());
    click(&mut ui, "capture-sweep");
    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().project.status()),
        "Idle"
    );

    click(&mut ui, "output");
    click(&mut ui, "output-option-0");
    assert!(ui.debug_bounds("route-unavailable").is_none());
}

#[test]
fn resizing_keeps_the_output_dropdown_open_until_an_outside_click() {
    let (cx, window, mut ui) = setup();
    select_hardware(&cx, &mut ui);
    click(&mut ui, "output");
    assert!(ui.debug_bounds("output-option-1").is_some());

    cx.simulate_window_resize(window.into(), size(px(1100.), px(700.)));
    cx.run_until_parked();

    assert!(ui.debug_bounds("output-option-1").is_some());
    click(&mut ui, "title-drag-space");
    assert!(ui.debug_bounds("output-option-1").is_none());

    let devices = cx.read(|cx| window.read(cx).unwrap().project.setup().devices);
    assert!(matches!(
        devices,
        Devices::Hardware(Hardware {
            host: 0,
            input: Some(0),
            output: Some(0),
            separate: false,
        })
    ));
}

#[test]
fn keyboard_selection_scrolls_to_the_last_channel_and_escape_dismisses_the_dropdown() {
    let (cx, window, mut ui) = setup();

    select_hardware(&cx, &mut ui);
    click(&mut ui, "output");
    ui.simulate_keystrokes("end");
    let last = ui.debug_bounds("output-option-15").unwrap();
    let trigger = ui.debug_bounds("output").unwrap();
    assert!(last.bottom() < trigger.bottom() + px(235.));
    ui.simulate_keystrokes("enter");

    let channels = cx.read(|cx| {
        let setup = window.read(cx).unwrap().project.setup();
        (setup.input, setup.output)
    });
    assert_eq!(channels, (0, 15));
    click(&mut ui, "output");
    ui.simulate_keystrokes("escape");
    assert!(ui.debug_bounds("output-option-15").is_none());
    assert!(ui.debug_bounds("route-unavailable").is_none());
}

#[test]
fn wheel_scroll_reaches_channels_beyond_the_first_page() {
    let (cx, window, mut ui) = setup();
    select_hardware(&cx, &mut ui);
    click(&mut ui, "output");
    let position = ui.debug_bounds("output-option-5").unwrap().center();
    let before = ui.debug_bounds("output-option-12").unwrap();

    ui.simulate_event(gpui::ScrollEvent {
        position,
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(-120.))),
        ..Default::default()
    });
    cx.run_until_parked();

    let after = ui.debug_bounds("output-option-12").unwrap();
    assert!(after.top() < before.top());
    click(&mut ui, "output-option-12");
    let channels = cx.read(|cx| {
        let setup = window.read(cx).unwrap().project.setup();
        (setup.input, setup.output)
    });
    assert_eq!(channels, (0, 12));
}

#[test]
fn device_discovery_starts_even_if_the_trigger_loses_focus() {
    let (cx, _, mut ui) = setup();
    let position = ui.debug_bounds("audio-device").unwrap().center();

    ui.simulate_mouse_down(position, gpui::MouseButton::Left, Default::default());
    ui.update(|window, cx| window.blur(cx));
    ui.simulate_mouse_up(position, gpui::MouseButton::Left, Default::default());
    cx.run_until_parked();

    click(&mut ui, "audio-host");
    assert!(ui.debug_bounds("audio-host-option-1").is_some());
}

#[test]
fn rescan_keeps_the_panel_stable_and_only_shows_progress_for_slow_scans() {
    let (mut cx, window, mut ui) = setup();
    select_hardware(&cx, &mut ui);
    click(&mut ui, "audio-device");
    let panel = ui.debug_bounds("audio-setup").unwrap();
    let picker = ui.debug_bounds("shared-device").unwrap();

    window
        .update(&mut cx, |view, _, cx| {
            view.refresh(std::future::pending(), cx)
        })
        .unwrap();
    cx.run_until_parked();

    assert_eq!(ui.debug_bounds("audio-setup"), Some(panel));
    assert_eq!(ui.debug_bounds("shared-device"), Some(picker));
    assert!(ui.debug_bounds("device-scan").is_none());

    cx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();

    assert_eq!(ui.debug_bounds("audio-setup"), Some(panel));
    assert_eq!(ui.debug_bounds("shared-device"), Some(picker));
    assert!(ui.debug_bounds("device-scan").is_some());
}

pub(super) fn start_delayed_rescan(
    cx: &mut TestAppContext,
    window: WindowHandle<MeasurementWorkspace>,
) {
    let delay = cx.executor().timer(std::time::Duration::from_secs(1));
    window
        .update(cx, |view, _, cx| {
            view.refresh(
                async move {
                    delay.await;
                    Ok(Vec::new())
                },
                cx,
            );
        })
        .unwrap();
}

#[test]
fn reopening_audio_setup_during_initial_discovery_shows_only_the_active_scan() {
    let (mut cx, window, mut ui) = setup();
    start_delayed_rescan(&mut cx, window);
    click(&mut ui, "audio-device");
    ui.simulate_keystrokes("escape");

    cx.executor()
        .advance_clock(std::time::Duration::from_millis(300));
    click(&mut ui, "audio-device");

    assert!(ui.debug_bounds("device-scan").is_some());
    assert!(ui.debug_bounds("device-scan-waiting").is_none());
}

#[test]
fn rescan_closes_pickers_that_refer_to_the_previous_device_list() {
    for (picker, option) in [
        ("input", "input-option-0"),
        ("output", "output-option-1"),
        ("audio-host", "audio-host-option-1"),
        ("shared-device", "shared-device-option-1"),
    ] {
        let (mut cx, window, mut ui) = setup();
        select_hardware(&cx, &mut ui);
        click(&mut ui, "output");
        click(&mut ui, "output-option-1");
        start_delayed_rescan(&mut cx, window);
        if matches!(picker, "audio-host" | "shared-device") {
            click(&mut ui, "audio-device");
        }
        click(&mut ui, picker);
        assert!(ui.debug_bounds(option).is_some(), "{picker}");

        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        cx.run_until_parked();

        assert!(ui.debug_bounds(option).is_none(), "{picker}");
        cx.read(|cx| {
            let view = window.read(cx).unwrap();
            let setup = view.project.setup();
            assert!(view.dropdown.is_none(), "{picker}");
            assert!(view.audio.menu.is_none(), "{picker}");
            assert_eq!((setup.input, setup.output), (0, 0), "{picker}");
        });
    }
}

#[test]
fn rescan_does_not_interrupt_a_project_rate_edit() {
    let (mut cx, window, mut ui) = setup();
    click(&mut ui, "audio-device");
    cx.run_until_parked();
    start_delayed_rescan(&mut cx, window);

    click(&mut ui, "project-rate");
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    click(&mut ui, "project-rate-option-1");

    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().project.setup().rate_hz()),
        44_100
    );
    assert!(ui.debug_bounds("device-scan").is_none());
}

#[test]
fn stalled_discovery_allows_switching_to_fake_audio_and_capturing() {
    let (mut cx, window, mut ui) = setup();
    select_hardware(&cx, &mut ui);
    window
        .update(&mut cx, |view, _, cx| {
            view.refresh(std::future::pending(), cx)
        })
        .unwrap();

    click(&mut ui, "audio-device");
    click(&mut ui, "audio-host");
    click(&mut ui, "audio-host-option-0");
    click(&mut ui, "project-rate");
    click(&mut ui, "project-rate-option-1");
    ui.simulate_keystrokes("escape");
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    click(&mut ui, "audio-device");
    cx.run_until_parked();

    assert!(ui.debug_bounds("magnitude").is_some());
    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().project.setup().rate_hz()),
        44_100
    );
    assert!(ui.debug_bounds("device-scan").is_some());
}

#[test]
fn a_failed_discovery_can_be_retried() {
    let (mut cx, window, mut ui) = setup();
    click(&mut ui, "audio-device");
    cx.run_until_parked();

    window
        .update(&mut cx, |view, _, cx| {
            view.refresh(
                async { Err(std::io::Error::other("worker unavailable")) },
                cx,
            );
        })
        .unwrap();
    cx.run_until_parked();

    assert!(ui.debug_bounds("device-scan-error").is_some());

    click(&mut ui, "rescan");
    cx.run_until_parked();
    click(&mut ui, "audio-host");

    assert!(ui.debug_bounds("device-scan-error").is_none());
    assert!(ui.debug_bounds("audio-host-option-1").is_some());
}

#[test]
fn rescan_invalidates_hardware_channels_but_keeps_the_project_rate() {
    let (cx, window, mut ui) = setup();
    select_hardware(&cx, &mut ui);
    click(&mut ui, "output");
    ui.simulate_keystrokes("end enter");
    click(&mut ui, "capture-audio-setup");
    click(&mut ui, "project-rate");
    click(&mut ui, "project-rate-option-1");

    click(&mut ui, "rescan");
    cx.run_until_parked();
    ui.simulate_keystrokes("escape");

    let setup = cx.read(|cx| window.read(cx).unwrap().project.setup());
    assert_eq!(setup.rate_hz(), 44_100);
    assert_eq!((setup.input, setup.output), (0, 0));
    assert!(ui.debug_bounds("output").is_none());
}

#[test]
fn hiding_capture_keeps_device_setup_available_without_channel_controls() {
    let (cx, _, mut ui) = setup();
    select_hardware(&cx, &mut ui);
    click(&mut ui, "actions-capture");
    click(&mut ui, "Close tile");

    click(&mut ui, "audio-device");

    assert!(ui.debug_bounds("shared-device").is_some());
    assert!(ui.debug_bounds("project-rate").is_some());
    assert!(ui.debug_bounds("input").is_none());
    assert!(ui.debug_bounds("output").is_none());
}

#[test]
fn busy_alsa_output_keeps_the_shared_device_visible_without_enabling_capture() {
    for size in [shell::minimum_window_size(), shell::default_window_size()] {
        let (cx, window, mut ui) = setup();
        cx.simulate_window_resize(window.into(), size);
        click(&mut ui, "audio-device");
        cx.run_until_parked();
        for id in [
            "audio-host",
            "audio-host-option-4",
            "shared-device",
            "shared-device-option-1",
        ] {
            click(&mut ui, id);
        }

        ui.simulate_keystrokes("escape");
        assert!(ui.debug_bounds("input").is_some());
        assert!(ui.debug_bounds("output").is_none());
        assert!(ui.debug_bounds("route-unavailable").is_some());
        click(&mut ui, "capture-sweep");
        cx.read(|cx| {
            let view = window.read(cx).unwrap();
            assert_eq!(view.device_name(), "Analog");
            assert_eq!(view.project.status(), "Idle");
        });
    }
}

#[test]
fn audio_setup_explains_unverified_devices_until_rescan() {
    for (width, height) in [(1000., 610.), (1440., 900.)] {
        let (cx, window, mut ui) = setup();
        cx.simulate_window_resize(window.into(), size(px(width), px(height)));
        cx.run_until_parked();
        click(&mut ui, "audio-device");
        cx.run_until_parked();
        for id in [
            "audio-host",
            "audio-host-option-2",
            "input-device",
            "input-device-option-1",
        ] {
            click(&mut ui, id);
        }
        assert!(ui.debug_bounds("setup-route-error").is_none());

        click(&mut ui, "output-device");
        click(&mut ui, "output-device-option-1");

        let warning = ui.debug_bounds("setup-route-error").unwrap();
        assert!(warning.top() >= ui.debug_bounds("output-device").unwrap().bottom());
        assert!(warning.bottom() <= ui.debug_bounds("audio-setup").unwrap().bottom());
        assert!(ui.debug_bounds("audio-setup").unwrap().bottom() <= px(height));

        click(&mut ui, "rescan");
        cx.run_until_parked();
        assert!(ui.debug_bounds("setup-route-error").is_none());
    }
}

#[test]
fn first_hardware_sweep_can_be_stopped_from_the_footer_with_capture_hidden() {
    for size in [shell::minimum_window_size(), shell::default_window_size()] {
        let (cx, window, mut ui) = setup();
        cx.simulate_window_resize(window.into(), size);
        cx.run_until_parked();
        select_hardware(&cx, &mut ui);

        let tile = ui.debug_bounds("pane-capture").unwrap();
        let action = ui.debug_bounds("capture-sweep").unwrap();
        assert!(action.bottom() <= tile.bottom());
        assert!(ui.debug_bounds("meter-1").unwrap().bottom() < action.top());
        click(&mut ui, "capture-sweep");
        assert!(ui.debug_bounds("stop-sweep").is_some());
        click(&mut ui, "actions-capture");
        click(&mut ui, "Close tile");
        assert!(ui.debug_bounds("pane-capture").is_none());
        assert!(ui.debug_bounds("capture-activity").is_some());

        click(&mut ui, "stop");
        finish_capture(&cx);

        let cancelled = ui.debug_bounds("Sweep cancelled").unwrap();
        assert_eq!(cancelled.center().x, size.width / 2.);
        assert!(ui.debug_bounds("capture-error").is_none());
        cx.read(|cx| {
            let project = &window.read(cx).unwrap().project;
            assert_eq!(project.status(), "Cancelled");
            assert!(project.sweeps().is_empty());
        });
    }
}

#[test]
fn a_rescan_blocks_capture_on_the_old_device_list() {
    let (mut cx, window, mut ui) = setup();
    select_hardware(&cx, &mut ui);
    start_delayed_rescan(&mut cx, window);
    cx.run_until_parked();

    click(&mut ui, "capture-sweep");

    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().project.status()),
        "Idle"
    );
}

pub(super) fn select_pipewire(ui: &mut VisualTestContext) {
    for id in [
        "audio-host",
        "audio-host-option-3",
        "project-rate",
        "project-rate-option-1",
        "input-device",
        "input-device-option-1",
        "output-device",
        "output-device-option-1",
    ] {
        click(ui, id);
    }
}

#[test]
fn pipewire_confirmation_applies_only_to_the_chosen_settings() {
    for (width, height) in [(1000., 610.), (1440., 900.)] {
        let (cx, window, mut ui) = setup();
        cx.simulate_window_resize(window.into(), size(px(width), px(height)));
        cx.run_until_parked();
        click(&mut ui, "audio-device");
        cx.run_until_parked();
        select_pipewire(&mut ui);
        click(&mut ui, "project-rate");
        click(&mut ui, "project-rate-option-2");
        assert!(ui.debug_bounds("confirm-pipewire").is_none());
        assert!(ui.debug_bounds("setup-route-error").is_some());
        click(&mut ui, "project-rate");
        click(&mut ui, "project-rate-option-1");
        let consent = ui.debug_bounds("confirm-pipewire").unwrap();
        assert!(consent.bottom() <= px(height));
        assert!(ui.debug_bounds("audio-setup").unwrap().bottom() <= px(height));
        ui.simulate_keystrokes("escape");
        ui.simulate_keystrokes("c");
        click(&mut ui, "capture-sweep");
        assert_eq!(
            cx.read(|cx| window.read(cx).unwrap().project.status()),
            "Idle"
        );

        for id in [
            "input",
            "input-option-1",
            "output",
            "output-option-2",
            "audio-device",
            "confirm-pipewire",
        ] {
            click(&mut ui, id);
        }
        ui.simulate_keystrokes("escape");
        ui.simulate_keystrokes("c");
        assert_eq!(
            cx.read(|cx| window.read(cx).unwrap().project.status()),
            "Idle"
        );
        click(&mut ui, "capture-sweep");
        finish_capture(&cx);

        cx.read(|cx| {
            let project = &window.read(cx).unwrap().project;
            let measurement = project.measurement().unwrap();
            let recording = measurement.source();
            assert!((measurement.impulse_peak().unwrap().seconds - 0.01).abs() < 0.00003);
            assert_eq!(recording.config().host, "PipeWire");
            assert_eq!(recording.config().rate_hz, 44_100);
            assert_eq!(recording.playback().output.index, 2);
            assert_eq!(recording.inputs()[0].channel.index, 1);
        });
        assert!(ui.debug_bounds("pipewire-warning").is_some());
        assert!(ui.debug_bounds("Requested buffer").is_some());
        click(&mut ui, "capture-sweep");
        assert!(ui.debug_bounds("stop-sweep").is_some());
        ui.simulate_keystrokes("escape");
        finish_capture(&cx);
        assert_eq!(
            cx.read(|cx| window.read(cx).unwrap().project.sweeps().len()),
            1
        );

        for id in ["output", "output-option-0", "output", "output-option-2"] {
            click(&mut ui, id);
        }
        click(&mut ui, "capture-sweep");
        assert!(ui.debug_bounds("stop-sweep").is_none());
        for id in ["audio-device", "confirm-pipewire", "rescan"] {
            click(&mut ui, id);
        }
        cx.run_until_parked();
        assert!(ui.debug_bounds("confirm-pipewire").is_none());
        assert!(ui.debug_bounds("input-device").is_some());
        assert!(ui.debug_bounds("output-device").is_some());
        cx.read(|cx| {
            let view = window.read(cx).unwrap();
            let Devices::Hardware(devices) = view.project.setup().devices else {
                panic!("host lost")
            };
            assert_eq!(view.hardware_host(devices).unwrap().name, "PipeWire");
            assert_eq!((devices.input, devices.output), (None, None));
        });
        ui.simulate_keystrokes("escape");
        click(&mut ui, "capture-sweep");
        assert!(ui.debug_bounds("stop-sweep").is_none());
        assert!(ui.debug_bounds("pipewire-warning").is_some());
    }
}

#[test]
fn display_scale_keeps_audio_setup_and_the_focused_rate_list_anchored() {
    for size in [shell::minimum_window_size(), shell::default_window_size()] {
        let (cx, window, mut ui) = setup();
        cx.simulate_window_resize(window.into(), size);
        cx.run_until_parked();
        click(&mut ui, "audio-device");
        cx.run_until_parked();
        click(&mut ui, "project-rate");
        ui.simulate_keystrokes("down");

        for scale in [1., 1.25, 1.5, 2., 1.5, 1.25, 1.] {
            ui.simulate_scale_factor_change(scale);
            cx.run_until_parked();
            // Windows can report the move first and the whole-pixel client size later.
            let rounded = size.to_device_pixels(scale).to_pixels(scale);
            cx.simulate_window_resize(window.into(), rounded);
            cx.run_until_parked();

            let field = ui.debug_bounds("project-rate").unwrap();
            let list = ui.debug_bounds("project-rate-options").unwrap();
            assert!((list.right() - field.right()).abs() <= px(1. / scale));
            assert!(list.top() >= field.bottom());
        }

        ui.simulate_keystrokes("enter escape");
        assert_eq!(
            cx.read(|cx| window.read(cx).unwrap().project.setup().rate_hz()),
            44_100
        );
    }
}

#[test]
fn tab_out_of_expanded_last_picker_dismisses_quick_audio_setup() {
    let (cx, _, mut ui) = setup();
    click(&mut ui, "audio-device");
    cx.run_until_parked();
    click(&mut ui, "device");
    assert!(ui.debug_bounds("device-options").is_some());

    ui.simulate_keystrokes("tab");
    assert!(ui.debug_bounds("audio-setup").is_none());
    assert!(ui.debug_bounds("device-options").is_none());
}

#[test]
fn settings_keeps_pipewire_confirmation_and_done_reachable_at_maximum_zoom() {
    let (cx, _, mut ui) = setup();
    for id in [
        "settings",
        "interface-scale",
        "interface-scale-option-4",
        "settings-audio",
    ] {
        click(&mut ui, id);
    }
    cx.run_until_parked();

    select_pipewire(&mut ui);
    let dialog = ui.debug_bounds("settings-dialog").unwrap();
    let done = ui.debug_bounds("settings-done").unwrap();
    assert!(dialog.bottom() <= shell::minimum_window_size().height);
    let consent = ui.debug_bounds("confirm-pipewire").unwrap();
    if consent.bottom() > done.top() {
        scroll_project(&cx, &mut ui, dialog.center(), -160.);
    }
    let consent = ui.debug_bounds("confirm-pipewire").unwrap();
    assert!(
        consent.right() <= dialog.right() && consent.bottom() <= done.top(),
        "{consent:?} {dialog:?}"
    );
    click(&mut ui, "confirm-pipewire");
    scroll_project(&cx, &mut ui, dialog.center(), -500.);
    let header = ui.debug_bounds("settings-audio").unwrap();
    assert!(ui.debug_bounds("audio-host").unwrap().top() < header.bottom());
    click(&mut ui, "settings-audio");
    ui.simulate_keystrokes("tab");
    let host = ui.debug_bounds("audio-host").unwrap();
    assert!(host.top() >= header.bottom(), "{host:?} {header:?}");
    ui.simulate_keystrokes("down");
    assert!(ui.debug_bounds("audio-host-option-0").is_some());
    ui.simulate_keystrokes("escape");
    click(&mut ui, "settings-done");
    assert!(ui.debug_bounds("settings-dialog").is_none());

    click(&mut ui, "audio-device");
    let popup = ui.debug_bounds("audio-setup").unwrap();
    scroll_project(&cx, &mut ui, popup.center(), -500.);
    ui.simulate_keystrokes("tab");
    let rescan = ui.debug_bounds("rescan").unwrap();
    assert!(rescan.top() >= popup.top(), "{rescan:?} {popup:?}");
}
