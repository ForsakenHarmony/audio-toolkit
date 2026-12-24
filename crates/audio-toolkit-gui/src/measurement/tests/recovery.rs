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

        assert!(ui.debug_bounds("capture-error").is_some());
        assert!(ui.debug_bounds("sweep-1").is_none());
        assert!(ui.debug_bounds("stop").is_none());
        cx.read(|cx| {
            let project = &window.read(cx).unwrap().project;
            let error = project.capture_error().unwrap();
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
