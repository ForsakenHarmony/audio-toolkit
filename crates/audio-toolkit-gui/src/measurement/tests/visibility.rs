use super::*;

#[test]
fn visibility_controls_keep_both_plots_in_sync_without_moving_the_inspector() {
    for (width, height) in [(1000., 610.), (1440., 900.)] {
        let (cx, window, mut ui) = setup();
        cx.simulate_window_resize(window.into(), size(px(width), px(height)));
        cx.run_until_parked();
        click(&mut ui, "capture-sweep");
        finish_capture(&cx);
        click(&mut ui, "audio-device");
        cx.run_until_parked();
        click(&mut ui, "project-rate");
        click(&mut ui, "project-rate-option-1");
        ui.simulate_keystrokes("escape");
        click(&mut ui, "capture-sweep");
        finish_capture(&cx);
        click(&mut ui, "sweep-1");

        let check = |ui: &mut VisualTestContext, first, second| {
            assert!(ui.debug_bounds("48,000 Hz").is_some());
            assert!(ui.debug_bounds("rate-mismatch-1").is_some());
            for (plot, one, two) in [
                ("magnitude", "magnitude-sweep-1", "magnitude-sweep-2"),
                ("impulse", "impulse-sweep-1", "impulse-sweep-2"),
            ] {
                assert_eq!(ui.debug_bounds(plot).is_some(), first || second);
                for (id, shown) in [(one, first), (two, second)] {
                    assert_eq!(ui.debug_bounds(id).is_some(), shown, "{plot} sweep {id}");
                }
            }
        };
        check(&mut ui, true, true);
        click(&mut ui, "eye-1");
        check(&mut ui, false, true);
        click(&mut ui, "eye-2");
        check(&mut ui, false, false);
        click(&mut ui, "solo");
        check(&mut ui, true, false);
        click(&mut ui, "show-all");
        check(&mut ui, true, true);
        click(&mut ui, "eye-1");
        click(&mut ui, "sweep-1");
        check(&mut ui, true, true);

        click(&mut ui, "tail");
        ui.simulate_keystrokes("home enter");
        click(&mut ui, "capture-sweep");
        finish_capture(&cx);
        assert!(ui.debug_bounds("eye-3").is_none());
        click(&mut ui, "solo");
        assert!(ui.debug_bounds("analysis-error").is_some());
        assert!(ui.debug_bounds("magnitude-sweep-1").is_some());
        assert!(ui.debug_bounds("impulse-sweep-2").is_some());
        click(&mut ui, "eye-1");
        assert!(ui.debug_bounds("analysis-error").is_some());
        assert!(ui.debug_bounds("impulse-sweep-1").is_none());
        assert!(ui.debug_bounds("magnitude-sweep-2").is_some());
    }
}

#[test]
fn narrow_plot_copies_keep_the_selected_visible_sweep_in_the_legend() {
    let (cx, _, mut ui) = setup();
    for _ in 0..2 {
        click(&mut ui, "capture-sweep");
        finish_capture(&cx);
    }

    click(&mut ui, "actions-magnitude");
    click(&mut ui, "Duplicate to right");

    let tile = ui.debug_bounds("pane-magnitude").unwrap();
    let key = ui.debug_bounds("magnitude-sweep-2").unwrap();
    assert!(tile.contains(&key.center()));
    assert!(key.right() <= ui.debug_bounds("range").unwrap().left());

    click(&mut ui, "sweep-1");
    assert!(ui.debug_bounds("magnitude-sweep-1").is_some());
    click(&mut ui, "eye-1");
    assert!(ui.debug_bounds("magnitude-sweep-1").is_none());
    assert!(ui.debug_bounds("magnitude-sweep-2").is_some());
}

#[test]
fn narrow_copies_keep_warnings_and_rate_markers_clear_of_the_peak_and_eye() {
    let (mut cx, window, mut ui) = setup();
    window
        .update(&mut cx, |view, _, cx| {
            view.project.capture_with_analysis_failure();
            cx.notify();
        })
        .unwrap();
    cx.run_until_parked();
    click(&mut ui, "audio-device");
    cx.run_until_parked();
    click(&mut ui, "project-rate");
    click(&mut ui, "project-rate-option-1");
    ui.simulate_keystrokes("escape");
    click(&mut ui, "actions-project");
    click(&mut ui, "Duplicate to right");

    let check = |ui: &mut VisualTestContext| {
        let id = ui.debug_bounds("#1").unwrap();
        let rate = ui.debug_bounds("rate-mismatch-1").unwrap();
        let warning = ui.debug_bounds("input-warning").unwrap();
        let status = ui.debug_bounds("status-1").unwrap();
        assert!(id.right() <= rate.left());
        assert!(rate.right() <= warning.left());
        assert!(warning.right() <= status.left());
        assert!(status.right() <= ui.debug_bounds("pane-project").unwrap().right());
    };
    check(&mut ui);
    assert!(ui.debug_bounds("eye-1").is_none());
    click(&mut ui, "retry-analysis");
    cx.run_until_parked();

    check(&mut ui);
    let eye = ui.debug_bounds("eye-1").unwrap();
    assert!(ui.debug_bounds("status-1").unwrap().right() <= eye.left());
    click(&mut ui, "eye-1");
    assert!(ui.debug_bounds("clipping-warning").is_some());
    assert!(ui.debug_bounds("impulse").is_none());
}
