use super::*;
use crate::capture::FakeInput;

#[test]
fn failed_operations_identify_the_route_and_allow_a_clean_recapture() {
    for (fault, operation, reason) in [
        (FakeInput::SetupFailure, "Prepare", "delay buffer"),
        (FakeInput::StreamFailure, "Stream", "complete frames"),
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
            let error = &project.capture_error().unwrap().summary;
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
    for (fault, operation, size) in [
        (
            FakeInput::SetupFailure,
            "recheck route",
            shell::minimum_window_size(),
        ),
        (
            FakeInput::StreamFailure,
            "timed out waiting for input",
            shell::default_window_size(),
        ),
    ] {
        let (mut cx, window, mut ui) = setup();
        cx.simulate_window_resize(window.into(), size);
        cx.run_until_parked();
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
        assert_eq!(error.center().x, size.width / 2.);
        assert!(error.right() < ui.debug_bounds("calibration").unwrap().left());
        assert!(ui.debug_bounds("capture-cancelled").is_none());
        assert!(ui.debug_bounds("stop").is_none());
        assert!(ui.debug_bounds("sweep-2").is_none());
        assert!(ui.debug_bounds("magnitude-sweep-1").is_some());
        assert!(ui.debug_bounds("clipping-warning").is_some());
        let alert = ui.update(|window, _| window.debug_a11y_tree_json().unwrap());
        for detail in [operation, "CoreAudio", "44,100 Hz", "USB", "Out 3", "In 2"] {
            assert!(alert.contains(detail), "missing {detail}");
        }

        ui.dispatch_action(shell::ResetLayout);
        click(&mut ui, "peak");
        ui.simulate_keystrokes("home");
        click(&mut ui, "capture-sweep");
        finish_capture(&cx);

        assert!(ui.debug_bounds("capture-error").is_none());
        assert!(ui.debug_bounds("magnitude-sweep-2").is_some());
        assert!(ui.debug_bounds("clipping-warning").is_none());
        cx.read(|cx| {
            let sweeps = window.read(cx).unwrap().project.sweeps();
            assert_eq!(sweeps.len(), 2);
            assert!(std::sync::Arc::ptr_eq(&first, &sweeps[0].recording));
            assert_eq!(
                sweeps[1].recording.playback().sweep.settings().peak_dbfs,
                -60.
            );
        });
    }
}
