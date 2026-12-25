use super::*;

#[test]
fn mixed_rate_sweeps_keep_their_own_cursor_readings_after_a_project_rate_change() {
    let (cx, window, mut ui) = setup();
    let capture = |ui: &mut VisualTestContext, rate| {
        select_project_rate(&cx, ui, rate);
        click(ui, "capture-sweep");
        finish_capture(&cx);
        cx.read(|cx| {
            let project = &window.read(cx).unwrap().project;
            project.measurement().unwrap().clone()
        })
    };

    let first = capture(&mut ui, "project-rate-option-1");
    let second = capture(&mut ui, "project-rate-option-3");

    assert_eq!(first.source().streams().input.rate_hz, 44_100);
    assert_eq!(second.source().streams().input.rate_hz, 96_000);
    let a = first.transfer_function();
    let b = second.transfer_function();
    assert_ne!(a[1].hz - a[0].hz, b[1].hz - b[0].hz);
    assert!(ui.debug_bounds("rate-mismatch-1").is_some());
    assert!(ui.debug_bounds("rate-mismatch-2").is_none());

    let compare = |ui: &mut VisualTestContext| {
        let plot = ui.debug_bounds("magnitude").unwrap();
        let first = ui.debug_bounds("magnitude-sweep-1").unwrap();
        let second = ui.debug_bounds("magnitude-sweep-2").unwrap();
        let at = |hz| {
            gpui::point(
                plot.left() + plot.size.width * audio_toolkit_plots::frequency_x(hz),
                plot.center().y,
            )
        };
        // The fake filtered return has taps [0.6, 0.25, -0.1] at each recording's rate.
        ui.simulate_click(at(10_000.), Default::default());
        assert!(first.contains(&ui.debug_bounds("trace-reading--2.34 dB").unwrap().center()));
        assert!(second.contains(&ui.debug_bounds("trace-reading--2.22 dB").unwrap().center()));

        // The 44.1 kHz sweep stops at 19,845 Hz.
        ui.simulate_click(at(19_900.), Default::default());
        assert!(first.contains(&ui.debug_bounds("trace-reading-—").unwrap().center()));
        assert!(second.contains(&ui.debug_bounds("trace-reading--2.20 dB").unwrap().center()));
    };
    compare(&mut ui);

    select_project_rate(&cx, &mut ui, "project-rate-option-0");
    cx.read(|cx| {
        let view = window.read(cx).unwrap();
        assert_eq!(view.device_summary().as_ref(), "Fake audio · 48 kHz");
        for (index, original) in [first, second].iter().enumerate() {
            let item = view.project.sweep(index);
            assert!(std::sync::Arc::ptr_eq(&item.recording, original.source()));
            assert!(std::sync::Arc::ptr_eq(
                item.measurement().unwrap(),
                original
            ));
        }
    });

    for size in [shell::minimum_window_size(), shell::default_window_size()] {
        cx.simulate_window_resize(window.into(), size);
        cx.run_until_parked();
        assert!(ui.debug_bounds("rate-mismatch-1").is_some());
        assert!(ui.debug_bounds("rate-mismatch-2").is_some());
        assert!(ui.debug_bounds("impulse-sweep-1").is_some());
        assert!(ui.debug_bounds("impulse-sweep-2").is_some());
        compare(&mut ui);
    }
}

#[test]
fn visibility_controls_keep_both_plots_in_sync_without_moving_the_inspector() {
    for (width, height) in [(1000., 610.), (1440., 900.)] {
        let (cx, window, mut ui) = setup();
        cx.simulate_window_resize(window.into(), size(px(width), px(height)));
        cx.run_until_parked();
        click(&mut ui, "capture-sweep");
        finish_capture(&cx);
        select_44_1_khz(&cx, &mut ui);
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
    select_44_1_khz(&cx, &mut ui);
    click(&mut ui, "actions-project");
    click(&mut ui, "Duplicate to right");

    let check = |ui: &mut VisualTestContext| {
        let id = ui.debug_bounds("#1").unwrap();
        let rate = ui.debug_bounds("rate-mismatch-1").unwrap();
        let warning = ui.debug_bounds("input-warning").unwrap();
        let status = ui.debug_bounds("status-1").unwrap();
        let heading = ui.debug_bounds("peak-heading").unwrap();
        assert_eq!(heading.right(), status.right());
        assert!(id.right() <= rate.left());
        assert!(rate.right() <= warning.left());
        assert!(warning.right() <= status.left());
        assert!(status.right() <= ui.debug_bounds("pane-project").unwrap().right());
    };
    check(&mut ui);
    let status = ui.debug_bounds("status-1").unwrap();
    assert!(ui.debug_bounds("eye-1").is_none());
    click(&mut ui, "retry-analysis");
    cx.run_until_parked();

    check(&mut ui);
    let eye = ui.debug_bounds("eye-1").unwrap();
    assert_eq!(status.left(), ui.debug_bounds("status-1").unwrap().left());
    assert!(ui.debug_bounds("status-1").unwrap().right() <= eye.left());
    cx.simulate_window_resize(window.into(), size(px(1440.), px(900.)));
    cx.run_until_parked();
    check(&mut ui);

    click(&mut ui, "eye-1");
    assert!(ui.debug_bounds("clipping-warning").is_some());
    assert!(ui.debug_bounds("impulse").is_none());
}

#[test]
fn tab_reveals_offscreen_eyes_without_selecting_their_recordings() {
    let (cx, window, mut ui) = setup();
    for _ in 0..3 {
        click(&mut ui, "capture-sweep");
        finish_capture(&cx);
    }
    click(&mut ui, "actions-project");
    click(&mut ui, "Duplicate below");
    click(&mut ui, "sweep-3");

    let controls = ui.debug_bounds("show-all").unwrap();
    let last = ui.debug_bounds("sweep-3").unwrap();
    scroll_project(&cx, &mut ui, last.center(), 60.);
    assert!(ui.debug_bounds("eye-3").unwrap().top() >= controls.top());

    ui.simulate_keystrokes("tab");
    assert!(ui.debug_bounds("eye-3").unwrap().bottom() <= controls.top());
    ui.simulate_keystrokes("shift-tab shift-tab");
    let eye = ui.debug_bounds("eye-1").unwrap();
    let tile = ui.debug_bounds("pane-project").unwrap();
    assert!(
        eye.top() >= tile.top() + px(audio_toolkit_tiling::TILE_HEADER_HEIGHT),
        "{eye:?} {tile:?}"
    );

    // Returning to the tree must reveal its active descendant even when
    // the navigation key leaves the selection unchanged.
    for key in ["end", "shift-tab"] {
        assert!(ui.debug_bounds("sweep-3").unwrap().bottom() > controls.top());
        ui.simulate_keystrokes(key);
        assert!(
            ui.debug_bounds("sweep-3").unwrap().bottom() <= controls.top(),
            "{key}"
        );
        ui.simulate_keystrokes("tab shift-tab shift-tab");
    }

    press_space(&mut ui);

    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().project.selection()),
        Some(2)
    );
    assert!(ui.debug_bounds("magnitude-sweep-1").is_none());
    assert!(ui.debug_bounds("impulse-sweep-2").is_some());

    // Home selects the hidden sweep without changing its visibility.
    ui.simulate_keystrokes("home");
    assert!(ui.debug_bounds("impulse-sweep-1").is_none());
    ui.simulate_keystrokes("tab");
    press_space(&mut ui);
    assert!(ui.debug_bounds("impulse-sweep-1").is_some());
    press_space(&mut ui);
    assert!(ui.debug_bounds("impulse-sweep-1").is_none());
    assert!(ui.debug_bounds("impulse-sweep-2").is_some());

    // Shift-Tab can leave the eye for the tree on that same sweep.
    let first = ui.debug_bounds("sweep-1").unwrap();
    scroll_project(&cx, &mut ui, first.center(), -60.);
    assert!(ui.debug_bounds("sweep-1").unwrap().top() < first.top());

    ui.simulate_keystrokes("shift-tab");
    assert_eq!(ui.debug_bounds("sweep-1").unwrap(), first);
    ui.simulate_keystrokes("tab");

    // Capture moves the selection and scrolls the old eye out of view.
    ui.simulate_keystrokes("c");
    finish_capture(&cx);
    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().project.selection()),
        Some(3)
    );
    assert!(tile.contains(&ui.debug_bounds("eye-4").unwrap().center()));
    press_space(&mut ui);
    assert!(ui.debug_bounds("impulse-sweep-1").is_none());
    // Space on the tree toggles the new selection. Tab reaches its eye.
    assert!(ui.debug_bounds("impulse-sweep-4").is_none());
    ui.simulate_keystrokes("tab");
    press_space(&mut ui);
    assert!(ui.debug_bounds("impulse-sweep-4").is_some());
}

#[test]
fn narrowest_plot_fits_a_double_digit_sweep_and_overflow_count() {
    let (mut cx, window, mut ui) = setup();
    narrow_plot(&mut cx, window);
    for _ in 0..11 {
        click(&mut ui, "capture-sweep");
        finish_capture(&cx);
    }

    let legend = ui.debug_bounds("plot-legend").unwrap();
    let key = ui.debug_bounds("magnitude-sweep-11").unwrap();
    let more = ui.debug_bounds("legend-overflow").unwrap();
    assert!(legend.left() <= key.left(), "{legend:?} {key:?}");
    assert!(key.right() <= more.left());
    assert!(more.right() <= legend.right(), "{legend:?} {more:?}");
    assert!(legend.right() <= ui.debug_bounds("actions-magnitude").unwrap().left());
}

#[test]
fn single_sweep_legend_keeps_recording_details_off_both_plots_until_requested() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    select_44_1_khz(&cx, &mut ui);

    for (width, height) in [(1000., 610.), (1440., 900.)] {
        cx.simulate_window_resize(window.into(), size(px(width), px(height)));
        cx.run_until_parked();
        assert!(ui.debug_bounds("rate-mismatch-1").is_some());
        for selector in ["magnitude-sweep-1", "impulse-sweep-1"] {
            let key = ui.debug_bounds(selector).unwrap();
            assert!(key.size.width <= px(135.), "{selector} {key:?}");
            assert!(ui.debug_bounds("trace-source-details").is_none());

            ui.simulate_mouse_move(key.center(), None, Default::default());
            cx.executor()
                .advance_clock(std::time::Duration::from_secs(1));
            cx.run_until_parked();
            assert!(ui.debug_bounds("trace-source-details").is_some());

            ui.simulate_mouse_move(gpui::point(px(1.), px(1.)), None, Default::default());
            cx.run_until_parked();
        }
    }
}

#[test]
fn tab_exposes_the_single_sweep_source_until_focus_leaves() {
    let (cx, _, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);

    for (scale, selector) in [
        ("range", "magnitude-sweep-1"),
        ("duration", "impulse-sweep-1"),
    ] {
        click(&mut ui, scale);
        ui.simulate_keystrokes("escape shift-tab");

        let key = ui.debug_bounds(selector).unwrap();
        let tip = ui
            .debug_bounds("trace-source-details")
            .expect("keyboard tooltip");
        assert!(
            tip.top() >= key.bottom() && tip.top() < key.bottom() + px(12.),
            "{tip:?}"
        );

        ui.simulate_keystrokes("tab");
        assert!(ui.debug_bounds("trace-source-details").is_none());
    }
}
