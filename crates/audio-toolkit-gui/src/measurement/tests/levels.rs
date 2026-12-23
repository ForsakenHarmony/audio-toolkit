use super::*;
use crate::capture::FakeInput;
use std::{
    cell::{Cell, RefCell},
    sync::Arc,
};

#[test]
fn levels_follow_the_selected_input_above_the_sweep_action() {
    let (cx, window, mut ui) = setup();

    for (width, height) in [(1000., 610.), (1440., 900.)] {
        cx.simulate_window_resize(window.into(), size(px(width), px(height)));
        cx.run_until_parked();

        click(&mut ui, "input");
        ui.simulate_keystrokes("end enter");

        let playback = ui.debug_bounds("Out −∞ dBFS").unwrap();
        let input = ui.debug_bounds("In 2 −∞ dBFS").unwrap();
        assert!(playback.top() > ui.debug_bounds("peak").unwrap().bottom());
        assert!(input.top() > playback.bottom());
        assert!(input.bottom() < ui.debug_bounds("capture-sweep").unwrap().top());
        assert!(ui.debug_bounds("clip-clear-1").is_some());

        click(&mut ui, "input");
        ui.simulate_keystrokes("home enter");
        assert!(ui.debug_bounds("In 1 −∞ dBFS").is_some());
    }
}

#[test]
fn live_readings_follow_playback_and_stop_works_in_the_hidden_recording_tail() {
    let (mut cx, window, mut ui) = setup();
    click(&mut ui, "input");
    ui.simulate_keystrokes("end enter");
    click(&mut ui, "peak");
    ui.simulate_keystrokes("end");
    let job = start_interactive_sweep(&mut cx, window, FakeInput::Normal);
    let stop = ui.debug_bounds("stop").unwrap().center();
    let ui = RefCell::new(ui);
    let status = || cx.read(|cx| window.read(cx).unwrap().project.status());

    let result = job.run(|_| {
        let mut ui = ui.borrow_mut();
        if ui.debug_bounds("pane-capture").is_some() && status() == "Playing and recording · 50%" {
            ui.update(|window, cx| window.simulate_next_frame(cx));
            cx.run_until_parked();
            assert!(ui.debug_bounds("Out −6.0 dBFS").is_some());
            assert!(ui.debug_bounds("In 2 −8.5 dBFS").is_some());
            assert!(ui.debug_bounds("clip-clear-1").is_some());
            assert!(ui.debug_bounds("Playing and recording · 50%").is_some());
            click(&mut ui, "actions-capture");
            click(&mut ui, "Close tile");
            assert!(ui.debug_bounds("pane-capture").is_none());
            assert!(ui.debug_bounds("Playing and recording · 50%").is_some());
        }
        if status() == "Playing and recording · 96%" {
            ui.update(|window, cx| window.simulate_next_frame(cx));
            cx.run_until_parked();
            assert!(ui.debug_bounds("pane-capture").is_none());
            assert!(ui.debug_bounds("Playing and recording · 96%").is_some());
            assert_eq!(ui.debug_bounds("stop").unwrap().center(), stop);
            click(&mut ui, "stop");
        }
    });

    assert!(matches!(
        result,
        Err(audio_toolkit_measurement::CaptureError::Cancelled)
    ));
    window
        .update(&mut cx, |view, _, cx| {
            assert!(view.project.captured(result).is_none());
            assert_eq!(view.project.status(), "Cancelled");
            cx.notify();
        })
        .unwrap();
    cx.run_until_parked();
    let mut ui = ui.into_inner();
    assert!(ui.debug_bounds("sweep-1").is_none());
    ui.simulate_keystrokes("c");
    finish_capture(&cx);
    assert!(ui.debug_bounds("magnitude-sweep-1").is_some());
}

#[test]
fn native_hits_survive_quiet_blocks_and_acknowledgment_without_following_rounding() {
    for (signal, hit) in [(FakeInput::I16Max, true), (FakeInput::I32BelowMax, false)] {
        let (mut cx, window, mut ui) = setup();
        click(&mut ui, "input");
        ui.simulate_keystrokes("end enter");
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
                if n == 1 {
                    assert!(ui.debug_bounds("In 2 0.0 dBFS").is_some());
                } else {
                    assert!(ui.debug_bounds("In 2 −∞ dBFS").is_some());
                }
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
    }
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
            let job = view.project.start().unwrap();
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
    assert!(ui.debug_bounds("meter-tick--20").is_some());
    click(&mut ui, "actions-capture");
    click(&mut ui, "Duplicate to right");
    assert!(ui.debug_bounds("meter-tick--20").is_none());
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

        let tile = ui.debug_bounds("pane-capture").unwrap();
        for (id, reading) in [
            ("meter-bar-0", "Out −∞ dBFS"),
            ("meter-bar-1", "In 1 −∞ dBFS"),
        ] {
            let bar = ui.debug_bounds(id).unwrap();
            let value = ui.debug_bounds(reading).unwrap();
            assert!(bar.size.width >= px(38.), "{id}: {bar:?} in {tile:?}");
            assert!(bar.left() >= tile.left() && bar.right() <= tile.right());
            assert!(value.left() >= tile.left() && value.right() <= tile.right());
            assert!(bar.bottom() <= value.top());
        }
    }
}
