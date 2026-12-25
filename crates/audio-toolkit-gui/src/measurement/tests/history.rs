use super::*;

fn drag(
    ui: &mut VisualTestContext,
    start: gpui::Point<gpui::Pixels>,
    end: gpui::Point<gpui::Pixels>,
) {
    ui.simulate_mouse_move(start, None, Default::default());
    ui.simulate_mouse_down(start, gpui::MouseButton::Left, Default::default());
    ui.simulate_mouse_move(end, gpui::MouseButton::Left, Default::default());
    ui.simulate_mouse_up(end, gpui::MouseButton::Left, Default::default());
}

#[test]
fn dragging_the_inspector_scrollbar_leaves_space_below_the_last_field() {
    for (width, height) in [(1000., 610.), (1440., 900.)] {
        let (cx, window, mut ui) = setup();
        cx.simulate_window_resize(window.into(), size(px(width), px(height)));
        cx.run_until_parked();
        click(&mut ui, "capture-sweep");
        finish_capture(&cx);

        let pane = ui.debug_bounds("pane-inspector").unwrap();
        let start = gpui::point(pane.right() - px(4.), pane.top() + px(36.));
        let end = gpui::point(start.x, pane.bottom() - px(2.));
        drag(&mut ui, start, end);
        cx.run_until_parked();

        let last = ui.debug_bounds("Min. round trip").unwrap();
        assert!(last.bottom() <= pane.bottom() - px(16.));
        assert!(last.bottom() > pane.bottom() - px(30.));
    }
}

#[test]
fn collapsing_measurements_keeps_the_selection_and_capture_reopens_the_group() {
    let (cx, window, mut ui) = setup();
    ui.simulate_accessibility_activation();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);

    click(&mut ui, "Measurements");

    assert!(ui.debug_bounds("sweep-1").is_none());
    assert!(ui.debug_bounds("magnitude-sweep-1").is_some());
    assert!(ui.debug_bounds("Actual rate").is_some());

    click(&mut ui, "capture-sweep");
    finish_capture(&cx);

    assert!(ui.debug_bounds("sweep-1").is_some());
    assert!(ui.debug_bounds("sweep-2").is_some());
    assert!(ui.debug_bounds("magnitude-sweep-2").is_some());
    click(&mut ui, "sweep-2");
    ui.simulate_keystrokes("left");
    assert!(ui.debug_bounds("sweep-2").is_none());
    let tree_focus = ui.update(|window, cx| window.focused(cx).unwrap());

    ui.simulate_keystrokes("right up");

    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().project.selection()),
        Some(0)
    );
    assert!(ui.update(|window, _| tree_focus.is_focused(window)));
}

#[test]
fn sweep_selection_keeps_the_inspector_and_plots_on_the_recorded_route() {
    for (width, height) in [(1000., 610.), (1440., 900.)] {
        let (cx, window, mut ui) = setup();
        cx.simulate_window_resize(window.into(), size(px(width), px(height)));
        cx.run_until_parked();
        let tree = ui.debug_bounds("pane-project").unwrap();
        let inspector = ui.debug_bounds("pane-inspector").unwrap();
        assert_eq!(tree.bottom() + px(GUTTER), inspector.top());
        assert_eq!(
            tree.right() + px(GUTTER),
            ui.debug_bounds("pane-magnitude").unwrap().left()
        );
        assert!(ui.debug_bounds("sweep-1").is_none());

        click(&mut ui, "capture-sweep");
        finish_capture(&cx);

        assert!(ui.debug_bounds("rate-mismatch-1").is_none());

        select_44_1_khz(&cx, &mut ui);
        click(&mut ui, "input");
        ui.simulate_keystrokes("end enter");
        click(&mut ui, "capture-sweep");
        finish_capture(&cx);

        assert!(ui.debug_bounds("rate-mismatch-1").is_some());
        assert!(ui.debug_bounds("rate-mismatch-2").is_none());
        assert!(ui.debug_bounds("44,100 Hz").is_some());
        assert!(ui.debug_bounds("Output 1 → Input 2").is_some());

        click(&mut ui, "sweep-1");

        assert!(ui.debug_bounds("48,000 Hz").is_some());
        assert!(ui.debug_bounds("Output 1 → Input 1").is_some());
        assert!(ui.debug_bounds("Output 1 → Input 2").is_none());
        assert!(ui.debug_bounds("impulse").is_some());
        assert!(ui.debug_bounds("magnitude").is_some());
        cx.read(|cx| {
            let project = &window.read(cx).unwrap().project;
            assert_eq!(
                project.measurement().unwrap().source().config().rate_hz,
                48_000
            );
            assert_eq!(project.setup().rate_hz(), 44_100);
        });
    }
}

fn split_project_with_failed_sweeps() -> (TestAppContext, VisualTestContext) {
    let (mut cx, window, mut ui) = setup();
    window
        .update(&mut cx, |view, _, cx| {
            for _ in 0..6 {
                view.project.capture_with_analysis_failure();
            }
            cx.notify();
        })
        .unwrap();
    cx.run_until_parked();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    click(&mut ui, "actions-project");
    click(&mut ui, "Duplicate below");
    click(&mut ui, "sweep-7");
    ui.simulate_keystrokes("home");
    (cx, ui)
}

#[test]
fn tab_between_recovery_controls_reveals_the_same_row_after_scrolling() {
    let (cx, mut ui) = split_project_with_failed_sweeps();
    ui.simulate_keystrokes("tab");
    let retry = ui.debug_bounds("retry-analysis").unwrap();
    scroll_project(&cx, &mut ui, retry.center(), -60.);
    assert!(ui.debug_bounds("retry-analysis").unwrap().bottom() < retry.top());

    ui.simulate_keystrokes("tab");
    assert_eq!(ui.debug_bounds("retry-analysis").unwrap(), retry);

    press_space(&mut ui);
    cx.run_until_parked();
    assert!(ui.debug_bounds("eye-1").is_some());
}

#[test]
fn minimum_project_height_reveals_the_focused_part_of_a_failed_sweep() {
    let (cx, mut ui) = split_project_with_failed_sweeps();
    ui.simulate_keystrokes("tab");
    let tile = ui.debug_bounds("pane-project").unwrap();
    let divider = gpui::point(tile.center().x, tile.top() - px(GUTTER / 2.));
    drag(&mut ui, divider, gpui::point(divider.x, tile.bottom()));
    cx.run_until_parked();
    let tile = ui.debug_bounds("pane-project").unwrap();
    assert_eq!(tile.size.height, px(68.));
    let top = tile.top() + px(audio_toolkit_tiling::TILE_HEADER_HEIGHT);
    let bottom = ui.debug_bounds("show-all").unwrap().top();
    let check = |ui: &mut VisualTestContext, selector| {
        let bounds = ui.debug_bounds(selector).unwrap();
        assert!(
            bounds.top() >= top && bounds.bottom() <= bottom,
            "{selector} {bounds:?} outside {top:?}..{bottom:?}"
        );
    };

    check(&mut ui, "preview-trigger");
    for (key, target) in [
        ("shift-tab", "sweep-1"),
        ("tab", "preview-trigger"),
        ("tab", "retry-analysis"),
        ("shift-tab", "preview-trigger"),
        ("shift-tab", "sweep-1"),
    ] {
        ui.simulate_keystrokes(key);
        check(&mut ui, target);
    }

    ui.simulate_keystrokes("tab tab");
    press_space(&mut ui);
    cx.run_until_parked();
    check(&mut ui, "eye-1");
}

#[test]
fn retry_click_keeps_a_partially_scrolled_row_still_until_mouse_up() {
    let (cx, mut ui) = split_project_with_failed_sweeps();
    click(&mut ui, "show-all");
    let retry = ui.debug_bounds("retry-analysis").unwrap();
    scroll_project(&cx, &mut ui, retry.center(), -22.);

    let scrolled = ui.debug_bounds("retry-analysis").unwrap();
    assert!(scrolled.top() < retry.top(), "{retry:?} {scrolled:?}");
    ui.simulate_mouse_down(
        scrolled.center(),
        gpui::MouseButton::Left,
        Default::default(),
    );
    assert_eq!(ui.debug_bounds("retry-analysis").unwrap(), scrolled);
    ui.simulate_mouse_up(
        scrolled.center(),
        gpui::MouseButton::Left,
        Default::default(),
    );
    cx.run_until_parked();

    assert!(ui.debug_bounds("eye-1").is_some());
}

#[test]
fn retry_restores_both_traces_without_replaying_and_keeps_the_input_warning() {
    for hidden in [false, true] {
        let (mut cx, window, mut ui) = setup();
        if hidden {
            cx.simulate_window_resize(window.into(), size(px(1440.), px(900.)));
            cx.run_until_parked();
            click(&mut ui, "actions-inspector");
            click(&mut ui, "Close tile");
        }
        let source = window
            .update(&mut cx, |view, _, cx| {
                let source = view.project.capture_with_analysis_failure();
                cx.notify();
                source
            })
            .unwrap();
        cx.run_until_parked();

        assert!(ui.debug_bounds("input-warning").is_some());
        assert_eq!(ui.debug_bounds("clipping-warning").is_some(), !hidden);
        assert!(ui.debug_bounds("eye-1").is_none());
        assert!(ui.debug_bounds("magnitude").is_none());
        assert!(ui.debug_bounds("impulse").is_none());

        click(&mut ui, "retry-analysis");
        cx.run_until_parked();

        assert!(ui.debug_bounds("retry-analysis").is_none());
        assert!(ui.debug_bounds("sweep-2").is_none());
        assert!(ui.debug_bounds("input-warning").is_some());
        assert_eq!(ui.debug_bounds("clipping-warning").is_some(), !hidden);
        assert!(ui.debug_bounds("magnitude").is_some());
        assert!(ui.debug_bounds("impulse").is_some());

        click(&mut ui, "eye-1");
        assert!(ui.debug_bounds("impulse").is_none());
        assert_eq!(ui.debug_bounds("clipping-warning").is_some(), !hidden);
        cx.read(|cx| {
            let project = &window.read(cx).unwrap().project;
            assert!(std::sync::Arc::ptr_eq(
                project.measurement().unwrap().source(),
                &source
            ));
        });
    }
}

#[test]
fn cancelling_a_new_sweep_restores_the_short_tail_guidance_with_inspector_hidden() {
    let (mut cx, window, mut ui) = setup();
    ui.simulate_accessibility_activation();
    click(&mut ui, "actions-inspector");
    click(&mut ui, "Close tile");
    click(&mut ui, "tail");
    ui.simulate_keystrokes("home enter");
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    assert!(ui.debug_bounds("capture-error").is_some());

    select_44_1_khz(&cx, &mut ui);
    click(&mut ui, "capture-sweep");
    click(&mut ui, "stop");
    finish_capture(&cx);

    let cancelled = ui.debug_bounds("Sweep cancelled").unwrap();
    let guidance = ui.debug_bounds("capture-error").unwrap();
    let alert = ui.update(|window, _| window.debug_a11y_tree_json().unwrap());
    assert!(alert.contains(r#""Response outlasted recording""#));
    assert!(
        alert.contains("Analyze Sweep 1 · Fake audio · 48,000 Hz · Out 1 → In 1 · Filtered return")
    );
    assert!(alert.contains("Output device ID Filtered return · Input device ID Filtered return"));
    assert!(alert.contains("Select a longer tail"));
    assert!(cancelled.right() < guidance.left());
    assert!(guidance.right() < ui.debug_bounds("calibration").unwrap().left());
    assert!(ui.debug_bounds("retry-analysis").is_none());
    assert!(ui.debug_bounds("sweep-2").is_none());

    for control in [
        "settings",
        "interface-scale",
        "interface-scale-option-4",
        "settings-done",
    ] {
        click(&mut ui, control);
    }

    let enlarged = ui.debug_bounds("capture-error").unwrap();
    let calibration = ui.debug_bounds("calibration").unwrap();
    let stopped = ui.debug_bounds("Sweep cancelled").unwrap();
    assert!(stopped.right() < enlarged.left());
    assert!(enlarged.right() < calibration.left());
    assert!(enlarged.size.width > guidance.size.width);

    let other = cx.open_window(shell::minimum_window_size(), MeasurementWorkspace::new);
    let mut second = VisualTestContext::from_window(other.into(), &cx);
    second.simulate_keystrokes("c");

    let owner = ui.debug_bounds("audio-owner").unwrap();
    let cancellation = ui.debug_bounds("Sweep cancelled").unwrap();
    let error = ui.debug_bounds("capture-error").unwrap();
    assert!(owner.right() < cancellation.left());
    assert!(cancellation.right() < error.left());
    assert!(error.right() < ui.debug_bounds("calibration").unwrap().left());
    assert_eq!(cancellation.size.width, stopped.size.width);
    assert_eq!(error.size.width, enlarged.size.width);

    finish_capture(&cx);
    cx.simulate_window_resize(window.into(), shell::default_window_size());
    cx.run_until_parked();
    let wide = ui.debug_bounds("capture-error").unwrap();
    assert_eq!(enlarged.size.width, wide.size.width);
}

#[test]
fn narrow_inspector_copies_give_the_rate_and_device_the_full_row_width() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    let fields = [
        ("Actual rate", "48,000 Hz"),
        ("Output device", "Filtered return"),
    ];
    for (label, value) in fields {
        assert!(ui.debug_bounds(label).unwrap().right() <= ui.debug_bounds(value).unwrap().left());
    }

    click(&mut ui, "actions-inspector");
    click(&mut ui, "Duplicate to right");

    for (width, height) in [(1000., 610.), (1440., 900.)] {
        cx.simulate_window_resize(window.into(), size(px(width), px(height)));
        cx.run_until_parked();
        let tile = ui.debug_bounds("pane-inspector").unwrap();
        for (label, value) in fields {
            let label = ui.debug_bounds(label).unwrap();
            let value = ui.debug_bounds(value).unwrap();
            assert!(value.top() >= label.bottom());
            assert_eq!(value.left(), label.left());
            assert!(value.left() >= tile.left() && value.right() <= tile.right());
            assert_eq!(value.size.width, label.size.width);
        }
    }
}

#[test]
fn narrow_project_copies_keep_sweep_numbers_visible_after_a_rate_change() {
    let (cx, window, mut ui) = setup();
    for _ in 0..2 {
        click(&mut ui, "capture-sweep");
        finish_capture(&cx);
    }
    select_44_1_khz(&cx, &mut ui);

    click(&mut ui, "actions-project");
    click(&mut ui, "Duplicate to right");

    for (width, height) in [(1000., 610.), (1440., 900.)] {
        cx.simulate_window_resize(window.into(), size(px(width), px(height)));
        cx.run_until_parked();
        let first = ui.debug_bounds("#1").expect("first sweep number");
        let second = ui.debug_bounds("#2").expect("second sweep number");
        let rate = ui.debug_bounds("rate-mismatch-1").unwrap();
        assert!(first.size.width > px(0.) && first.right() <= rate.left());
        assert!(second.top() >= first.bottom());

        ui.simulate_mouse_move(rate.center(), None, Default::default());
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        cx.run_until_parked();
        assert!(ui.debug_bounds("recorded-rate-details").is_some());

        ui.simulate_click(first.center(), Default::default());
        assert!(ui.debug_bounds("magnitude-sweep-1").is_some());
        let tile = ui.debug_bounds("pane-project").unwrap();
        let left_number = second.center() - gpui::point(tile.size.width + px(GUTTER), px(0.));
        ui.simulate_click(left_number, Default::default());
        assert!(ui.debug_bounds("magnitude-sweep-2").is_some());
        click(&mut ui, "solo");
        assert!(ui.debug_bounds("impulse-sweep-1").is_none());
        let left_all = ui.debug_bounds("show-all").unwrap().center()
            - gpui::point(tile.size.width + px(GUTTER), px(0.));
        ui.simulate_click(left_all, Default::default());
        assert!(ui.debug_bounds("impulse-sweep-1").is_some());
        click(&mut ui, "eye-2");
        assert!(ui.debug_bounds("magnitude-sweep-2").is_none());
        ui.simulate_click(left_number, Default::default());
        assert!(ui.debug_bounds("magnitude-sweep-2").is_some());
    }
}

#[test]
fn both_project_tiles_keep_the_selected_sweep_visible_after_a_split() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "tail");
    ui.simulate_keystrokes("home enter");
    for _ in 0..10 {
        click(&mut ui, "capture-sweep");
        finish_capture(&cx);
    }

    let recovery = ui.debug_bounds("sweep-recovery").unwrap();
    assert!(recovery.bottom() <= ui.debug_bounds("pane-project").unwrap().bottom());

    click(&mut ui, "actions-project");
    click(&mut ui, "Duplicate below");

    let tree = ui.debug_bounds("pane-project").unwrap();
    let last = ui.debug_bounds("sweep-10").unwrap();
    assert!(ui.debug_bounds("sweep-recovery").unwrap().bottom() <= tree.bottom());
    assert!(last.bottom() <= tree.bottom());
    assert!(last.top() > tree.top());

    // Duplicate selectors report the lower tile. Click the last visible row
    // of the original tile to check which sweep is actually at its bottom.
    let upper_bottom = tree.top() - px(GUTTER);
    let upper_row = gpui::point(
        last.center().x,
        upper_bottom - (tree.bottom() - last.center().y),
    );
    ui.simulate_click(upper_row, Default::default());

    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().project.selection()),
        Some(9)
    );
    assert!(ui.debug_bounds("magnitude").is_none());

    let start = gpui::point(
        tree.right() - px(4.),
        ui.debug_bounds("solo").unwrap().top() - px(6.),
    );
    let end = gpui::point(start.x, tree.top() + px(23.));
    drag(&mut ui, start, end);
    cx.run_until_parked();

    let folder = ui.debug_bounds("Measurements").unwrap();
    assert!(folder.top() > tree.top() + px(20.));
    assert!(folder.bottom() <= tree.bottom());
    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().project.selection()),
        Some(9)
    );
    assert!(ui.debug_bounds("magnitude").is_none());
}

#[test]
fn the_footer_does_not_offer_analysis_retry_for_a_new_capture_error() {
    let (mut cx, window, mut ui) = setup();
    click(&mut ui, "actions-inspector");
    click(&mut ui, "Close tile");
    window
        .update(&mut cx, |view, _, cx| {
            view.project.capture_with_analysis_failure();
            view.project.next_input = crate::capture::FakeInput::SetupFailure;
            let job = view.project.start(&[]).unwrap();
            view.project.captured(job.run(|_| {}));
            cx.notify();
        })
        .unwrap();
    cx.run_until_parked();

    let tree = ui.debug_bounds("pane-project").unwrap();
    assert!(ui.debug_bounds("capture-error").is_some());
    assert!(tree.contains(&ui.debug_bounds("retry-analysis").unwrap().center()));

    click(&mut ui, "Measurements");

    assert!(ui.debug_bounds("capture-error").is_some());
    assert!(ui.debug_bounds("retry-analysis").is_none());

    click(&mut ui, "Measurements");
    click(&mut ui, "retry-analysis");
    cx.run_until_parked();
    assert!(ui.debug_bounds("magnitude-sweep-1").is_some());
    assert!(ui.debug_bounds("capture-error").is_none());
}

#[test]
fn only_the_selected_failed_sweep_has_a_single_preview_row() {
    for (width, height) in [(1000., 610.), (1440., 900.)] {
        let (cx, window, mut ui) = setup();
        cx.simulate_window_resize(window.into(), size(px(width), px(height)));
        cx.run_until_parked();
        click(&mut ui, "capture-sweep");
        finish_capture(&cx);
        click(&mut ui, "tail");
        ui.simulate_keystrokes("home enter");
        click(&mut ui, "capture-sweep");
        finish_capture(&cx);

        let sweep = ui.debug_bounds("sweep-2").unwrap();
        let recovery = ui.debug_bounds("sweep-recovery").unwrap();
        assert_eq!(recovery.top(), sweep.bottom());
        assert_eq!(recovery.size.height, sweep.size.height);
        assert!(ui.debug_bounds("retry-analysis").is_none());
        click(&mut ui, "sweep-2");
        assert!(ui.debug_bounds("recording-preview").is_none());

        ui.simulate_keystrokes("tab enter");
        assert!(ui.debug_bounds("recording-preview").is_some());
        ui.simulate_keystrokes("escape");
        assert!(ui.debug_bounds("recording-preview").is_none());
        click(&mut ui, "preview-trigger");
        click(&mut ui, "close-preview");
        assert!(ui.debug_bounds("recording-preview").is_none());
        click(&mut ui, "preview-trigger");
        click(&mut ui, "sweep-1");

        assert!(ui.debug_bounds("recording-preview").is_none());
        assert!(ui.debug_bounds("sweep-recovery").is_none());
        assert!(ui.debug_bounds("magnitude-sweep-1").is_some());
    }
}

#[test]
fn collapsing_the_project_group_moves_retry_to_the_footer() {
    let (mut cx, window, mut ui) = setup();
    window
        .update(&mut cx, |view, _, cx| {
            view.project.capture_with_analysis_failure();
            cx.notify();
        })
        .unwrap();
    cx.run_until_parked();
    let tree = ui.debug_bounds("pane-project").unwrap();
    let retry = ui.debug_bounds("retry-analysis").unwrap();
    assert!(tree.contains(&retry.center()));

    click(&mut ui, "Measurements");

    assert!(ui.debug_bounds("sweep-recovery").is_none());
    assert!(ui.debug_bounds("retry-analysis").unwrap().top() > tree.bottom());
    click(&mut ui, "retry-analysis");
    cx.run_until_parked();
    assert!(ui.debug_bounds("magnitude-sweep-1").is_some());
    assert!(ui.debug_bounds("retry-analysis").is_none());
}

#[test]
fn starting_a_capture_dismisses_the_preview_and_one_escape_stops_playback() {
    let (cx, _, mut ui) = setup();
    click(&mut ui, "tail");
    ui.simulate_keystrokes("home enter");
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    for try_reopening in [false, true] {
        click(&mut ui, "preview-trigger");
        assert!(ui.debug_bounds("recording-preview").is_some());

        ui.simulate_keystrokes("c");

        assert!(ui.debug_bounds("stop").is_some());
        assert!(ui.debug_bounds("recording-preview").is_none());
        if try_reopening {
            click(&mut ui, "preview-trigger");
            assert!(ui.debug_bounds("recording-preview").is_none());
        }

        ui.simulate_keystrokes("escape");
        finish_capture(&cx);

        assert!(ui.debug_bounds("sweep-2").is_none());
        assert!(ui.debug_bounds("recording-preview").is_none());
    }
}

#[test]
fn opening_the_recording_preview_activates_its_project_tile() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "tail");
    ui.simulate_keystrokes("home enter");
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);

    click(&mut ui, "preview-trigger");

    assert!(ui.debug_bounds("recording-preview").is_some());
    cx.read(|cx| {
        let active = window
            .read(cx)
            .unwrap()
            .workspace
            .layout()
            .active()
            .unwrap();
        assert_eq!(active.pane, View::Project);
    });
}
