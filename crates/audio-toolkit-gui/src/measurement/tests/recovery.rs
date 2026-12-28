use super::*;
use crate::capture::FakeInput;

#[test]
fn failed_operations_identify_the_route_and_allow_a_clean_recapture() {
    for (fault, summary, operation, reason) in [
        (
            FakeInput::SetupFailure,
            "Delay buffer limit exceeded",
            "Prepare",
            "delay buffer",
        ),
        (
            FakeInput::StreamFailure,
            "Invalid audio block size",
            "Stream",
            "complete frames",
        ),
    ] {
        let (mut cx, window, mut ui) = setup();
        click(&mut ui, "audio-device");
        cx.run_until_parked();
        click(&mut ui, "project-rate");
        click(&mut ui, "project-rate-option-1");
        ui.simulate_keystrokes("escape");
        click(&mut ui, "input");
        ui.simulate_keystrokes("end enter");
        window
            .update(&mut cx, |view, _, _| view.project.next_input = fault)
            .unwrap();

        click(&mut ui, "capture-sweep");
        finish_capture(&cx);

        let error = ui.debug_bounds("capture-error").unwrap();
        assert_eq!(error.center().x, px(500.));
        ui.simulate_mouse_move(error.center(), None, Default::default());
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        cx.run_until_parked();
        assert!(ui.debug_bounds("capture-error-details").is_some());
        assert!(ui.debug_bounds("sweep-1").is_none());
        assert!(ui.debug_bounds("stop").is_none());
        cx.read(|cx| {
            let project = &window.read(cx).unwrap().project;
            let report = project.capture_error().unwrap();
            assert_eq!(report.summary, summary);
            let error = &report.details;
            for detail in [
                operation,
                "Filtered return",
                "44,100 Hz",
                "Out 1",
                "In 2",
                reason,
            ] {
                assert!(error.contains(detail), "missing {detail} in {error}");
            }
            assert!(project.sweeps().is_empty());
        });

        click(&mut ui, "capture-sweep");
        finish_capture(&cx);

        assert!(ui.debug_bounds("capture-error").is_none());
        assert!(ui.debug_bounds("magnitude-sweep-1").is_some());
        assert!(ui.debug_bounds("44,100 Hz").is_some());
        assert!(ui.debug_bounds("Output 1 → Input 2").is_some());
    }
}

#[test]
fn hardware_failure_keeps_the_previous_recording_and_allows_new_settings() {
    for (fault, reason, detail) in [
        (
            FakeInput::SetupFailure,
            "Input device unavailable",
            "recheck route",
        ),
        (
            FakeInput::StreamFailure,
            "Input timed out",
            "timed out waiting for input",
        ),
    ] {
        let (mut cx, window, mut ui) = setup();
        ui.simulate_accessibility_activation();
        super::devices::select_hardware(&cx, &mut ui);
        super::devices::select_test_cable(&mut ui);
        window
            .update(&mut cx, |view, _, _| {
                view.project.next_input = FakeInput::I16Max
            })
            .unwrap();
        click(&mut ui, "capture-sweep");
        finish_capture(&cx);
        click(&mut ui, "clip-lit-1");
        let first = cx.read(|cx| {
            window
                .read(cx)
                .unwrap()
                .project
                .selected()
                .unwrap()
                .recording
                .clone()
        });

        window
            .update(&mut cx, |view, _, _| view.project.next_input = fault)
            .unwrap();
        click(&mut ui, "capture-sweep");
        click(&mut ui, "actions-capture");
        click(&mut ui, "Close tile");
        finish_capture(&cx);

        let error = ui.debug_bounds("capture-error").unwrap();
        assert!(error.right() < ui.debug_bounds("calibration").unwrap().left());
        assert!(ui.debug_bounds("capture-cancelled").is_none());
        assert!(ui.debug_bounds("stop").is_none());
        assert!(ui.debug_bounds("sweep-2").is_none());
        assert!(ui.debug_bounds("magnitude-sweep-1").is_some());
        assert!(ui.debug_bounds("clipping-warning").is_some());
        let alert = ui.update(|window, _| window.debug_a11y_tree_json().unwrap());
        let route = "CoreAudio · 44,100 Hz · Out 3 → In 2 · USB";
        assert!(
            alert.contains(&format!(r#""{reason}""#)),
            "missing standalone {reason}"
        );
        assert!(alert.contains(route));
        assert!(alert.contains(detail));
        let selected = format!("device ID {}", first.config().input_device);
        assert!(alert.contains(&selected));
        cx.read(|cx| {
            let project = &window.read(cx).unwrap().project;
            let details = &project.capture_error().unwrap().details;
            assert!(details.contains(route));
            assert!(details.contains(&selected));
        });

        assert_alert_fits(&cx, window, &mut ui);

        ui.dispatch_action(shell::ResetLayout);
        click(&mut ui, "peak");
        ui.simulate_keystrokes("home");
        click(&mut ui, "capture-sweep");
        finish_capture(&cx);

        assert!(ui.debug_bounds("capture-error").is_none());
        assert!(ui.debug_bounds("magnitude-sweep-2").is_some());
        assert!(ui.debug_bounds("clipping-warning").is_none());
        cx.read(|cx| {
            let project = &window.read(cx).unwrap().project;
            assert_eq!(project.sweeps().len(), 2);
            assert!(std::sync::Arc::ptr_eq(&first, project.sweep(0).recording));
            assert_eq!(
                project
                    .sweep(1)
                    .recording
                    .playback()
                    .sweep
                    .settings()
                    .peak_dbfs,
                -60.
            );
        });
    }
}

#[test]
fn a_short_hardware_tail_identifies_the_selected_device_and_allows_retry() {
    let (mut cx, window, mut ui) = setup();
    ui.simulate_accessibility_activation();
    super::devices::select_hardware(&cx, &mut ui);
    let mut capture_with_prefill = |ui: &mut VisualTestContext| {
        window
            .update(&mut cx, |view, _, _| {
                view.project.next_input = FakeInput::MinimumRoundTrip(1024);
            })
            .unwrap();
        click(ui, "capture-sweep");
        finish_capture(&cx);
    };

    click(&mut ui, "tail");
    ui.simulate_keystrokes("home enter");
    capture_with_prefill(&mut ui);

    let alert = ui.update(|window, _| window.debug_a11y_tree_json().unwrap());
    assert!(alert.contains(r#""Recording tail too short""#));
    assert!(alert.contains("Prepare sweep · CoreAudio · 48,000 Hz · Out 1 → In 1 · USB"));
    assert!(alert.contains("240 frames"));
    assert!(alert.contains("Select a longer tail"));
    assert!(alert.contains("device ID usb-42"));
    assert!(ui.debug_bounds("sweep-1").is_none());

    click(&mut ui, "tail");
    ui.simulate_keystrokes("end enter");
    capture_with_prefill(&mut ui);

    assert!(ui.debug_bounds("capture-error").is_none());
    assert!(ui.debug_bounds("sweep-1").is_some());
    cx.read(|cx| {
        let project = &window.read(cx).unwrap().project;
        let recording = project.selected().unwrap().recording;
        assert_eq!(recording.config().input_device, "usb-42");
        assert_eq!(recording.streams().minimum_round_trip_frames, Some(1024));
    });
}

#[test]
fn hardware_alerts_keep_the_route_in_details_at_both_window_sizes() {
    use crate::capture::{Failure, Report};
    use audio_toolkit_cpal::{CpalError, CpalFailure};

    for (host, failure, reason, operation) in [
        (
            "CoreAudio",
            CpalFailure::LatePlayback,
            "Playback too late",
            "play output",
        ),
        (
            "CoreAudio",
            CpalFailure::Overrun,
            "Input overrun",
            "record input",
        ),
        (
            "CoreAudio",
            CpalFailure::Underrun,
            "Output underrun",
            "play output",
        ),
        (
            "CoreAudio",
            CpalFailure::OutputFull,
            "Output queue full",
            "queue output",
        ),
        (
            "CoreAudio",
            CpalFailure::ShortTransfer("input"),
            "Incomplete audio block",
            "transfer input",
        ),
        (
            "CoreAudio",
            CpalFailure::Stopped,
            "Audio stopped",
            "stream audio",
        ),
        (
            "CoreAudio",
            CpalFailure::Timeout("input"),
            "Input timed out",
            "stream audio",
        ),
        (
            "ALSA",
            CpalFailure::AlsaConfiguration("output"),
            "ALSA setup unverified",
            "verify the ALSA output",
        ),
        (
            "CoreAudio",
            CpalFailure::Buffer("output", 1024),
            "Buffer size unsupported",
            "configure buffers",
        ),
    ] {
        let (mut cx, window, mut ui) = setup();
        super::devices::select_hardware(&cx, &mut ui);
        let route = format!("{host} · 192,000 Hz · Out 16 → In 16");
        let cause = CpalError {
            configuration: "device ID usb-0".into(),
            failure,
        };
        let report = Report::hardware(&route, cause);
        ui.simulate_accessibility_activation();

        window
            .update(&mut cx, |view, _, cx| {
                view.project.captured(Err(Failure::Failed(report)));
                cx.notify();
            })
            .unwrap();
        cx.run_until_parked();

        let alert = ui.update(|window, _| window.debug_a11y_tree_json().unwrap());
        assert!(alert.contains(&format!(r#""{reason}""#)));
        assert!(alert.contains(&route));
        assert!(alert.contains("device ID usb-0"));
        assert!(
            alert.contains(operation),
            "missing {operation} for {reason}"
        );
        assert_alert_fits(&cx, window, &mut ui);
    }
}

fn assert_alert_fits(
    cx: &TestAppContext,
    window: WindowHandle<MeasurementWorkspace>,
    ui: &mut VisualTestContext,
) {
    let minimum = ui.debug_bounds("capture-error").unwrap();
    let wider = shell::default_window_size();
    cx.simulate_window_resize(window.into(), wider);
    cx.run_until_parked();
    let expanded = ui.debug_bounds("capture-error").unwrap();

    assert_eq!(minimum.center().x, shell::minimum_window_size().width / 2.);
    assert_eq!(expanded.center().x, wider.width / 2.);
    assert_eq!(minimum.size.width, expanded.size.width);
}
