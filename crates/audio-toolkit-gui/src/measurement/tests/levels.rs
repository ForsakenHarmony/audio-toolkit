use super::*;
use crate::capture::FakeInput;
use std::{
    cell::{Cell, RefCell},
    sync::Arc,
};

fn accessible_readings(ui: &mut VisualTestContext) -> String {
    ui.update(|window, _| window.debug_a11y_tree_json().unwrap())
}

fn assert_inline_meters(ui: &mut VisualTestContext) {
    let tile = ui.debug_bounds("pane-capture").unwrap();
    let playback = ui.debug_bounds("meter-bar-0").unwrap();
    let input = ui.debug_bounds("meter-bar-1").unwrap();
    let clip = ui.debug_bounds("clip-clear-1").unwrap();

    assert_eq!(playback.left(), input.left());
    assert_eq!(playback.right(), input.right());
    assert!(input.left() >= tile.left() && input.right() <= tile.right());
    assert!(input.size.width > px(4.)); // The bar has 2 px of padding on each side.
    assert_eq!(input.center().y, clip.center().y);
    assert!(input.right() >= clip.left() && input.right() < clip.center().x);
}

#[test]
fn levels_follow_the_selected_input_above_the_sweep_action() {
    let (cx, window, mut ui) = setup();
    ui.simulate_accessibility_activation();

    for (width, height) in [(1000., 610.), (1440., 900.)] {
        cx.simulate_window_resize(window.into(), size(px(width), px(height)));
        cx.run_until_parked();

        click(&mut ui, "input");
        ui.simulate_keystrokes("end enter");

        let readings = accessible_readings(&mut ui);
        assert!(readings.contains("Out −∞ dBFS"));
        assert!(readings.contains("In 2 −∞ dBFS"));
        let playback = ui.debug_bounds("meter-0").unwrap();
        let input = ui.debug_bounds("meter-1").unwrap();
        assert!(playback.top() > ui.debug_bounds("peak").unwrap().bottom());
        assert!(input.top() > playback.bottom());
        assert!(input.bottom() < ui.debug_bounds("capture-sweep").unwrap().top());
        assert_inline_meters(&mut ui);

        click(&mut ui, "input");
        ui.simulate_keystrokes("home enter");
        assert!(accessible_readings(&mut ui).contains("In 1 −∞ dBFS"));
    }
}

#[test]
fn live_readings_follow_playback_and_stop_works_in_the_hidden_recording_tail() {
    check_hidden_stop(false);
}

#[test]
fn hardware_levels_and_hidden_stop_follow_the_selected_cable_during_recording() {
    check_hidden_stop(true);
}

fn select_second_input(cx: &TestAppContext, ui: &mut VisualTestContext, hardware: bool) {
    if hardware {
        super::devices::select_hardware(cx, ui);
        super::devices::select_test_cable(ui);
    } else {
        click(ui, "input");
        ui.simulate_keystrokes("end enter");
    }
}

fn check_hidden_stop(hardware: bool) {
    let (mut cx, window, mut ui) = setup();
    ui.simulate_accessibility_activation();
    select_second_input(&cx, &mut ui, hardware);
    click(&mut ui, "peak");
    ui.simulate_keystrokes("end");
    let job = start_interactive_sweep(&mut cx, window, FakeInput::Normal);
    let stop = ui.debug_bounds("stop").unwrap().center();
    let ui = RefCell::new(ui);
    let status = || cx.read(|cx| window.read(cx).unwrap().project.status());
    let stop_at = if hardware {
        "Playing and recording · 50%"
    } else {
        "Playing and recording · 96%"
    };

    let result = job.run(|_| {
        let mut ui = ui.borrow_mut();
        if ui.debug_bounds("pane-capture").is_some() && status() == "Playing and recording · 50%" {
            ui.update(|window, cx| window.simulate_next_frame(cx));
            cx.run_until_parked();
            let readings = accessible_readings(&mut ui);
            assert!(readings.contains("Out −6.0 dBFS"));
            assert!(readings.contains(if hardware {
                "In 2 −6.0 dBFS"
            } else {
                "In 2 −8.5 dBFS"
            }));
            assert!(ui.debug_bounds("clip-clear-1").is_some());
            assert!(ui.debug_bounds("Playing and recording · 50%").is_some());
            click(&mut ui, "actions-capture");
            click(&mut ui, "Close tile");

            ui.simulate_scale_factor_change(1.25);
            cx.run_until_parked();

            assert!(ui.debug_bounds("pane-capture").is_none());
            assert!(ui.debug_bounds("Playing and recording · 50%").is_some());
        }
        if status() == stop_at {
            ui.update(|window, cx| window.simulate_next_frame(cx));
            cx.run_until_parked();
            assert!(ui.debug_bounds("pane-capture").is_none());
            assert!(ui.debug_bounds(stop_at).is_some());
            assert!(ui.debug_bounds("stop").unwrap().contains(&stop));
            ui.simulate_click(stop, Default::default());
        }
    });

    assert!(matches!(result, Err(crate::capture::Failure::Cancelled)));
    window
        .update(&mut cx, |view, _, cx| {
            view.update_levels(cx);
            assert!(view.project.captured(result).is_none());
            assert_eq!(view.project.status(), "Cancelled");
            cx.notify();
        })
        .unwrap();
    cx.run_until_parked();
    let mut ui = ui.into_inner();
    assert!(ui.debug_bounds("sweep-1").is_none());
    if hardware {
        ui.dispatch_action(shell::ResetLayout);
        let readings = accessible_readings(&mut ui);
        assert!(readings.contains("Out −∞ dBFS"));
        assert!(readings.contains("In 2 −∞ dBFS"));
        click(&mut ui, "capture-sweep");
    } else {
        ui.simulate_keystrokes("c");
    }
    finish_capture(&cx);
    assert!(ui.debug_bounds("magnitude-sweep-1").is_some());
}

#[test]
fn native_hits_survive_quiet_blocks_and_acknowledgment_without_following_rounding() {
    check_native_hits(false);
}

#[test]
fn hardware_clip_follows_the_selected_input_through_analysis_retry_and_recapture() {
    check_native_hits(true);
}

fn check_native_hits(hardware: bool) {
    for (signal, hit) in [(FakeInput::I16Max, true), (FakeInput::I32BelowMax, false)] {
        let (mut cx, window, mut ui) = setup();
        ui.simulate_accessibility_activation();
        select_second_input(&cx, &mut ui, hardware);
        let job = start_interactive_sweep(&mut cx, window, signal);
        let ui = RefCell::new(ui);
        let block = Cell::new(0);

        let result = job.run(|_| {
            let n = block.get();
            block.set(n + 1);
            // Exchange runs before publication. The next exchange sees the previous block.
            if n == 1 || n == 2 {
                let mut ui = ui.borrow_mut();
                ui.update(|window, cx| window.simulate_next_frame(cx));
                cx.run_until_parked();
                assert_eq!(ui.debug_bounds("clip-lit-1").is_some(), hit);
                let reading = if n == 1 {
                    "In 2 0.0 dBFS"
                } else {
                    "In 2 −∞ dBFS"
                };
                assert!(accessible_readings(&mut ui).contains(reading));
            }
        });

        let recording = window
            .update(&mut cx, |view, _, cx| {
                let recording = view.project.captured(result).unwrap();
                view.project.fail_analysis(&recording);
                cx.notify();
                recording
            })
            .unwrap();
        cx.run_until_parked();
        let mut ui = ui.into_inner();
        assert_eq!(
            recording.inputs()[0].samples[0],
            if hit { 32767. / 32768. } else { 1. }
        );
        assert_eq!(ui.debug_bounds("clipping-warning").is_some(), hit);
        if hit {
            click(&mut ui, "clip-lit-1");
        }
        assert!(ui.debug_bounds("clip-clear-1").is_some());
        assert_eq!(ui.debug_bounds("clipping-warning").is_some(), hit);

        click(&mut ui, "retry-analysis");
        cx.run_until_parked();

        assert!(ui.debug_bounds("clip-clear-1").is_some());
        assert_eq!(ui.debug_bounds("clipping-warning").is_some(), hit);
        cx.read(|cx| {
            let project = &window.read(cx).unwrap().project;
            assert!(Arc::ptr_eq(
                &recording,
                project.measurement().unwrap().source()
            ));
        });

        click(&mut ui, "capture-sweep");
        finish_capture(&cx);

        assert!(ui.debug_bounds("clip-clear-1").is_some());
        assert!(ui.debug_bounds("clipping-warning").is_none());
        assert!(ui.debug_bounds("magnitude-sweep-2").is_some());
        click(&mut ui, "sweep-1");
        assert_eq!(ui.debug_bounds("clipping-warning").is_some(), hit);
    }
}

#[test]
fn completed_sweep_clears_the_bars_but_keeps_a_last_frame_clip() {
    let (mut cx, window, mut ui) = setup();
    ui.simulate_accessibility_activation();
    window
        .update(&mut cx, |view, _, _| {
            let last = view.project.setup().stimulus().frames() - 1;
            view.project.next_input = FakeInput::FullScaleAtFrame(last);
        })
        .unwrap();

    click(&mut ui, "capture-sweep");
    finish_capture(&cx);

    let readings = accessible_readings(&mut ui);
    assert!(readings.contains("Out −∞ dBFS"));
    assert!(readings.contains("In 1 −∞ dBFS · Clip"));
    assert!(ui.debug_bounds("clip-lit-1").is_some());
    assert!(ui.debug_bounds("clipping-warning").is_some());
    cx.read(|cx| {
        let project = &window.read(cx).unwrap().project;
        let recording = &project.selected().unwrap().recording;
        assert_eq!(recording.inputs()[0].samples.last(), Some(&1.));
    });
}

#[test]
fn changing_only_the_hardware_output_keeps_the_input_clip_indicator() {
    let (mut cx, window, mut ui) = setup();
    super::devices::select_separate_devices(&cx, &mut ui);
    window
        .update(&mut cx, |view, _, cx| {
            view.meters.update(cx, |meters, cx| {
                meters.set_input(0, Default::default(), 1, cx);
            });
        })
        .unwrap();
    cx.run_until_parked();
    assert!(ui.debug_bounds("clip-lit-1").is_some());

    click(&mut ui, "audio-device");
    click(&mut ui, "output-device");
    click(&mut ui, "output-device-option-0");
    ui.simulate_keystrokes("escape");
    assert!(ui.debug_bounds("clip-lit-1").is_some());

    click(&mut ui, "audio-device");
    click(&mut ui, "input-device");
    click(&mut ui, "input-device-option-0");
    ui.simulate_keystrokes("escape");
    assert!(ui.debug_bounds("clip-clear-1").is_some());
}

#[test]
fn a_hit_between_frames_stays_lit_until_the_next_sweep() {
    let (mut cx, window, mut ui) = setup();
    click(&mut ui, "input");
    ui.simulate_keystrokes("end enter");
    window
        .update(&mut cx, |view, _, _| {
            view.project.next_input = FakeInput::I16Max;
        })
        .unwrap();

    click(&mut ui, "capture-sweep");
    finish_capture(&cx);

    assert!(ui.debug_bounds("clip-lit-1").is_some());
    let warning = ui.debug_bounds("clipping-warning").unwrap();
    ui.simulate_mouse_move(warning.center(), None, Default::default());
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    assert!(ui.debug_bounds("clipping-warning-details").is_some());

    click(&mut ui, "output");
    ui.simulate_keystrokes("end enter");
    assert!(ui.debug_bounds("clip-lit-1").is_some());
    click(&mut ui, "audio-device");
    cx.run_until_parked();
    click(&mut ui, "project-rate");
    click(&mut ui, "project-rate-option-1");
    ui.simulate_keystrokes("escape");
    assert!(ui.debug_bounds("clip-lit-1").is_some());

    click(&mut ui, "capture-sweep");
    assert!(ui.debug_bounds("clip-clear-1").is_some());
    finish_capture(&cx);
    assert!(ui.debug_bounds("clipping-warning").is_none());
    click(&mut ui, "sweep-1");
    assert!(ui.debug_bounds("clipping-warning").is_some());
    assert!(ui.debug_bounds("clip-clear-1").is_some());
}

// Drive individual exchanges on the test thread so GPUI can draw between blocks.
fn start_interactive_sweep(
    cx: &mut TestAppContext,
    window: WindowHandle<MeasurementWorkspace>,
    signal: FakeInput,
) -> crate::capture::Job {
    let job = window
        .update(cx, |view, _, cx| {
            view.project.next_input = signal;
            let job = view.project.start(&view.audio.hosts).unwrap();
            cx.notify();
            job
        })
        .unwrap();
    cx.run_until_parked();
    job
}

#[test]
fn duplicate_capture_tiles_have_independent_focus_and_share_acknowledgment() {
    let (mut cx, window, mut ui) = setup();
    window
        .update(&mut cx, |view, _, _| {
            view.project.next_input = FakeInput::I16Max
        })
        .unwrap();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    click(&mut ui, "actions-capture");
    click(&mut ui, "Duplicate to right");
    let right = ui.debug_bounds("meter-1").unwrap();
    let tile = ui.debug_bounds("pane-capture").unwrap();
    let left = right.center() - gpui::point(tile.size.width + px(GUTTER), px(0.));

    ui.simulate_click(left, Default::default());
    let first = ui.update(|window, cx| window.focused(cx).unwrap());
    ui.simulate_keystrokes("shift-tab tab");
    assert!(ui.update(|window, _| first.is_focused(window)));
    ui.simulate_click(right.center(), Default::default());
    let second = ui.update(|window, cx| window.focused(cx).unwrap());

    assert_ne!(first, second);
    click(&mut ui, "clip-lit-1");
    assert!(ui.debug_bounds("clip-lit-1").is_none());
    assert!(ui.debug_bounds("clipping-warning").is_some());
}

#[test]
fn meters_fit_in_copies_of_default_and_minimum_width_capture_tiles() {
    for resize in [false, true] {
        let (_cx, _window, mut ui) = setup();
        if resize {
            let tile = ui.debug_bounds("pane-capture").unwrap();
            let start = gpui::point(tile.left() - px(GUTTER / 2.), tile.center().y);
            let end = start + gpui::point(px(100.), px(0.));
            ui.simulate_mouse_down(start, gpui::MouseButton::Left, Default::default());
            ui.simulate_mouse_move(end, gpui::MouseButton::Left, Default::default());
            ui.simulate_mouse_up(end, gpui::MouseButton::Left, Default::default());
            assert_eq!(
                ui.debug_bounds("pane-capture").unwrap().size.width,
                px(204.)
            );
        }

        click(&mut ui, "actions-capture");
        click(&mut ui, "Duplicate to right");

        assert_inline_meters(&mut ui);
    }
}
