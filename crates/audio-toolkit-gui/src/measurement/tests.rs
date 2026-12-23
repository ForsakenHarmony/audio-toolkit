use super::*;
use audio_toolkit_tiling::{Layout, Preset, GUTTER};
use gpui::{px, size, TestAppContext, VisualTestContext, WindowHandle};

fn setup() -> (
    TestAppContext,
    WindowHandle<MeasurementWorkspace>,
    VisualTestContext,
) {
    let mut cx = TestAppContext::single();
    let window = cx.open_window(size(px(1000.), px(610.)), MeasurementWorkspace::new);
    let ui = VisualTestContext::from_window(window.into(), &cx);
    (cx, window, ui)
}

fn click(ui: &mut VisualTestContext, selector: &'static str) {
    let point = ui
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("missing {selector}"))
        .center();
    ui.simulate_click(point, Default::default());
}

fn single_tile() -> (
    TestAppContext,
    WindowHandle<MeasurementWorkspace>,
    VisualTestContext,
) {
    let (mut cx, window, ui) = setup();
    window
        .update(&mut cx, |this, _, cx| {
            let id = TileId(0);
            let layout = Layout::new(Preset::leaf(id, View::Magnitude), id);
            this.workspace = Workspace::new(None, [("Measurement", layout)]);
            cx.notify();
        })
        .unwrap();
    cx.run_until_parked();
    (cx, window, ui)
}

#[test]
fn capture_and_plots_fit_between_the_title_bar_and_footer() {
    let (cx, window, mut ui) = setup();
    for (w, h) in [(1000., 610.), (1100., 700.), (1440., 900.)] {
        cx.simulate_window_resize(window.into(), size(px(w), px(h)));
        cx.run_until_parked();
        let magnitude = ui.debug_bounds("pane-magnitude").unwrap();
        let impulse = ui.debug_bounds("pane-impulse").unwrap();
        let capture = ui.debug_bounds("pane-capture").unwrap();
        assert_eq!(magnitude.top(), px(shell::TITLE_BAR_HEIGHT));
        assert_eq!(capture.top(), magnitude.top());
        assert_eq!(impulse.bottom(), px(h - shell::FOOTER_HEIGHT));
        assert_eq!(capture.bottom(), impulse.bottom());
        assert_eq!(magnitude.right() + px(GUTTER), capture.left());
        assert_eq!(impulse.top(), magnitude.bottom() + px(GUTTER));
        assert!(ui.debug_bounds("capture-sweep").unwrap().bottom() <= capture.bottom());
        assert!(ui.debug_bounds("settings").unwrap().bottom() <= capture.top());
        assert!(ui.debug_bounds("layout-Reset").unwrap().top() >= capture.bottom());
        assert!(ui.debug_bounds("add-layout").is_some());
    }
}

#[test]
fn tile_actions_and_footer_edit_the_same_layout() {
    let (_cx, _window, mut ui) = single_tile();
    let full = ui.debug_bounds("pane-magnitude").unwrap().size;

    click(&mut ui, "actions-magnitude");
    assert!(ui.debug_bounds("Maximize tile").is_none());
    click(&mut ui, "Duplicate to right");
    assert!(ui.debug_bounds("pane-magnitude").unwrap().size.width < full.width);

    click(&mut ui, "actions-magnitude");
    click(&mut ui, "Maximize tile");
    assert_eq!(ui.debug_bounds("pane-magnitude").unwrap().size, full);
    ui.simulate_keystrokes("escape");
    assert!(ui.debug_bounds("pane-magnitude").unwrap().size.width < full.width);

    click(&mut ui, "layout-Reset");
    assert_eq!(ui.debug_bounds("pane-magnitude").unwrap().size, full);
    click(&mut ui, "layout-Undo");
    assert!(ui.debug_bounds("pane-magnitude").unwrap().size.width < full.width);
    ui.simulate_keystrokes("ctrl-z");
    assert_eq!(ui.debug_bounds("pane-magnitude").unwrap().size, full);
}

#[test]
fn closing_the_last_tile_offers_the_measurement_views() {
    let (_cx, _window, mut ui) = single_tile();

    click(&mut ui, "actions-magnitude");
    click(&mut ui, "Close tile");

    assert!(ui.debug_bounds("empty-measurement").is_none());
    assert!(ui.debug_bounds("add-transport").is_none());
    assert!(ui.debug_bounds("add-capture").is_some());
    assert!(ui.debug_bounds("add-impulse").is_some());
    click(&mut ui, "add-magnitude");
    assert!(ui.debug_bounds("empty-measurement").is_some());
}

#[test]
fn settings_only_offer_relevant_shortcuts_and_resize_dismisses_the_menu() {
    let (cx, window, mut ui) = setup();

    click(&mut ui, "settings");
    assert!(ui.debug_bounds("Minor frequency lines").is_none());
    click(&mut ui, "Hide status bar shortcuts");
    assert!(cx.read(|cx| !window.read(cx).unwrap().show_shortcuts));
    click(&mut ui, "settings");
    assert!(ui.debug_bounds("Show status bar shortcuts").is_some());

    cx.simulate_window_resize(window.into(), size(px(1100.), px(700.)));
    cx.run_until_parked();

    assert!(ui.debug_bounds("Show status bar shortcuts").is_none());
    ui.simulate_keystrokes("enter");
    ui.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("enter").unwrap(),
    });
    assert!(ui.debug_bounds("Show status bar shortcuts").is_some());
}

#[test]
fn a_single_tile_can_be_copied_but_has_nowhere_to_move() {
    use gpui::{Modifiers, MouseButton};

    let (cx, window, mut ui) = single_tile();
    let grip = ui.debug_bounds("grip-magnitude").unwrap().center();
    let pane = ui.debug_bounds("pane-magnitude").unwrap();
    let edge = gpui::point(pane.left() + px(8.), pane.center().y);

    ui.simulate_mouse_down(grip, MouseButton::Left, Modifiers::default());
    ui.simulate_mouse_move(edge, MouseButton::Left, Modifiers::default());
    ui.simulate_mouse_up(edge, MouseButton::Left, Modifiers::default());

    assert!(!cx.read(|cx| window.read(cx).unwrap().tiling().can_undo()));

    let copy = Modifiers {
        alt: true,
        ..Default::default()
    };
    ui.simulate_mouse_down(grip, MouseButton::Left, copy);
    ui.simulate_mouse_move(edge, MouseButton::Left, copy);
    ui.simulate_mouse_up(edge, MouseButton::Left, copy);

    assert!(ui.debug_bounds("pane-magnitude").unwrap().size.width < pane.size.width);
    click(&mut ui, "layout-Undo");
    assert_eq!(ui.debug_bounds("pane-magnitude").unwrap(), pane);
}

#[test]
fn choosing_the_current_view_skips_an_undo_step() {
    let (cx, window, mut ui) = setup();

    click(&mut ui, "name-magnitude");
    click(&mut ui, "pick-magnitude");

    assert!(ui.debug_bounds("pick-magnitude").is_none());
    assert!(ui.debug_bounds("empty-measurement").is_some());
    assert!(!cx.read(|cx| window.read(cx).unwrap().tiling().can_undo()));
}

#[test]
fn project_name_is_optional_and_shared_across_layouts() {
    let (cx, window, mut ui) = setup();
    let title = || cx.read(|cx| window.read(cx).unwrap().workspace.title());

    click(&mut ui, "project-menu");
    assert!(ui.debug_bounds("Capture live").is_none());
    assert!(ui.debug_bounds("Remove layout").is_none());
    click(&mut ui, "New project…");
    ui.simulate_keystrokes("a escape");
    assert_eq!(title(), "Measurement · Audio Toolkit");

    click(&mut ui, "project-menu");
    click(&mut ui, "New project…");
    ui.simulate_keystrokes("l a b enter");
    assert_eq!(title(), "lab · Measurement · Audio Toolkit");

    click(&mut ui, "add-layout");
    ui.simulate_keystrokes("b enter");
    click(&mut ui, "project-menu");
    click(&mut ui, "Rename project");
    ui.simulate_keystrokes("d e s k enter");
    assert_eq!(title(), "desk · b · Audio Toolkit");
    ui.simulate_keystrokes("tab tab left");
    assert_eq!(title(), "desk · Measurement · Audio Toolkit");
    ui.simulate_keystrokes("right");
    assert_eq!(title(), "desk · b · Audio Toolkit");
    click(&mut ui, "layout-0");
    assert_eq!(title(), "desk · Measurement · Audio Toolkit");
}

#[test]
fn layout_copies_keep_independent_tiles_undo_and_reset() {
    let (_cx, _window, mut ui) = single_tile();
    let full = ui.debug_bounds("pane-magnitude").unwrap().size;
    click(&mut ui, "actions-magnitude");
    click(&mut ui, "Duplicate to right");
    let split = ui.debug_bounds("pane-magnitude").unwrap().size;

    click(&mut ui, "add-layout");
    ui.simulate_keystrokes("escape");
    assert!(ui.debug_bounds("layout-1").is_none());
    click(&mut ui, "add-layout");
    ui.simulate_keystrokes("s p l i t enter");
    click(&mut ui, "actions-magnitude");
    click(&mut ui, "Close tile");
    assert_eq!(ui.debug_bounds("pane-magnitude").unwrap().size, full);

    click(&mut ui, "layout-0");
    assert_eq!(ui.debug_bounds("pane-magnitude").unwrap().size, split);
    ui.simulate_keystrokes("ctrl-z");
    assert_eq!(ui.debug_bounds("pane-magnitude").unwrap().size, full);
    ui.simulate_keystrokes("right");
    click(&mut ui, "project-menu");
    click(&mut ui, "Reset layout");
    assert_eq!(ui.debug_bounds("pane-magnitude").unwrap().size, split);

    click(&mut ui, "project-menu");
    click(&mut ui, "Remove layout");
    assert!(ui.debug_bounds("layout-1").is_none());
    assert_eq!(ui.debug_bounds("pane-magnitude").unwrap().size, full);
}

#[test]
fn holding_tab_in_either_direction_stays_on_the_layout_bar() {
    let (cx, window, mut ui) = setup();
    let tabs = cx.read(|cx| window.read(cx).unwrap().title.tabs_focus.clone());

    for (keys, held) in [("tab tab", "tab"), ("tab shift-tab", "shift-tab")] {
        ui.simulate_keystrokes(keys);
        assert!(ui.update(|window, _| tabs.is_focused(window)));

        ui.simulate_event(KeyDownEvent {
            keystroke: gpui::Keystroke::parse(held).unwrap(),
            is_held: true,
            prefer_character_input: false,
        });

        assert!(ui.update(|window, _| tabs.is_focused(window)));
    }
}

#[test]
fn empty_project_accepts_channel_and_level_changes() {
    let (cx, window, mut ui) = setup();

    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().project.status()),
        "Idle"
    );
    assert!(ui.debug_bounds("empty-measurement").is_some());

    click(&mut ui, "input");
    ui.simulate_keystrokes("end enter");

    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().project.setup.input),
        1
    );

    click(&mut ui, "peak");
    for (key, expected) in [("home", -60.), ("end", -6.)] {
        ui.simulate_keystrokes(key);

        assert_eq!(
            cx.read(|cx| window.read(cx).unwrap().project.setup.sweep.peak_dbfs),
            expected
        );
    }
}

#[test]
fn c_starts_one_fake_sweep_and_escape_stops_it_before_restoring_a_tile() {
    let (cx, window, mut ui) = setup();
    let capture = ui.debug_bounds("capture-sweep").unwrap();

    ui.simulate_keystrokes("c");
    assert!(ui.debug_bounds("Preparing").is_some());
    assert_eq!(ui.debug_bounds("stop-sweep").unwrap(), capture);
    assert!(ui.debug_bounds("capture-sweep").is_none());
    click(&mut ui, "stop-sweep");
    finish_capture(&cx);
    assert!(ui.debug_bounds("capture-activity").is_none());

    click(&mut ui, "actions-magnitude");
    click(&mut ui, "Maximize tile");
    ui.simulate_keystrokes("c");
    assert!(ui.debug_bounds("Preparing").is_some());
    ui.simulate_keystrokes("escape");
    finish_capture(&cx);
    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().project.status()),
        "Cancelled"
    );
    assert!(ui.debug_bounds("pane-capture").is_none());
    ui.simulate_keystrokes("escape");
    assert!(ui.debug_bounds("capture-sweep").is_some());
}

#[test]
fn double_clicking_the_sweep_button_never_triggers_the_opposite_action() {
    let (cx, window, mut ui) = setup();
    let position = ui.debug_bounds("capture-sweep").unwrap().center();
    let second_click = |ui: &mut VisualTestContext| {
        ui.simulate_event(gpui::MouseDownEvent {
            position,
            button: gpui::MouseButton::Left,
            click_count: 2,
            ..Default::default()
        });
        ui.simulate_event(gpui::MouseUpEvent {
            position,
            button: gpui::MouseButton::Left,
            click_count: 2,
            ..Default::default()
        });
    };

    click(&mut ui, "capture-sweep");
    second_click(&mut ui);
    assert!(ui.debug_bounds("stop-sweep").is_some());

    click(&mut ui, "stop-sweep");
    finish_capture(&cx);
    assert!(ui.debug_bounds("capture-sweep").is_some());
    second_click(&mut ui);
    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().project.status()),
        "Cancelled"
    );
}

#[test]
fn capture_ignores_repeats_modifiers_menus_and_typing() {
    let (cx, window, mut ui) = setup();
    ui.simulate_event(KeyDownEvent {
        keystroke: gpui::Keystroke::parse("c").unwrap(),
        is_held: true,
        prefer_character_input: false,
    });
    ui.simulate_keystrokes("ctrl-c cmd-c shift-c");
    click(&mut ui, "settings");
    ui.simulate_keystrokes("c escape");
    click(&mut ui, "input");
    ui.simulate_keystrokes("c escape");
    click(&mut ui, "add-layout");
    ui.simulate_keystrokes("c enter");

    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().project.status()),
        "Idle"
    );
    ui.simulate_keystrokes("c");
    finish_capture(&cx);
    assert!(ui.debug_bounds("magnitude").is_some());
    assert!(ui.debug_bounds("impulse").is_some());
}

#[test]
fn hiding_capture_during_a_sweep_preserves_progress_and_stop() {
    let (mut cx, window, mut ui) = setup();
    let job = window
        .update(&mut cx, |view, _, cx| {
            let job = view.project.start().unwrap();
            cx.notify();
            job
        })
        .unwrap();
    cx.run_until_parked();
    let stop = ui.debug_bounds("stop").unwrap().center();
    let ui = std::cell::RefCell::new(ui);

    let result = job.run(|_| {
        let mut ui = ui.borrow_mut();
        if ui.debug_bounds("pane-capture").is_some() {
            click(&mut ui, "actions-capture");
            click(&mut ui, "Close tile");
            assert!(ui.debug_bounds("pane-capture").is_none());
            assert!(ui.debug_bounds("Playing and recording · 0%").is_some());
            return;
        }

        ui.update(|window, cx| window.simulate_next_frame(cx));
        cx.run_until_parked();
        if ui.debug_bounds("Playing and recording · 0%").is_some() {
            return;
        }
        assert!(ui.debug_bounds("Playing and recording · 1%").is_some());
        assert_eq!(ui.debug_bounds("stop").unwrap().center(), stop);
        click(&mut ui, "stop");
    });

    window
        .update(&mut cx, |view, _, cx| {
            assert!(view.project.captured(result).is_none());
            cx.notify();
        })
        .unwrap();

    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().project.status()),
        "Cancelled"
    );
}

fn finish_capture(cx: &TestAppContext) {
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
}

#[test]
fn keyboard_focus_can_reach_stop_without_a_capture_tile() {
    let (cx, window, mut ui) = single_tile();
    ui.simulate_keystrokes("c");
    assert!(ui.debug_bounds("stop").is_some());

    // Reset and Stop are the last two focusable controls in this layout.
    ui.simulate_keystrokes("shift-tab shift-tab enter");
    ui.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("enter").unwrap(),
    });
    finish_capture(&cx);

    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().project.status()),
        "Cancelled"
    );
    ui.simulate_keystrokes("c");
    assert!(ui.debug_bounds("Preparing").is_some());
    ui.simulate_keystrokes("escape");
    finish_capture(&cx);
}

#[test]
fn stop_in_the_footer_cancels_the_queued_capture_after_closing_its_tile() {
    let (cx, window, mut ui) = setup();
    assert!(ui.debug_bounds("Idle").is_none());
    assert!(ui.debug_bounds("capture-activity").is_none());
    click(&mut ui, "capture-sweep");
    assert!(ui.debug_bounds("Preparing").is_some());
    let activity = ui.debug_bounds("capture-activity").unwrap();
    assert_eq!(activity.center().x, px(500.));

    click(&mut ui, "actions-capture");
    click(&mut ui, "Close tile");
    assert!(ui.debug_bounds("pane-capture").is_none());
    assert_eq!(ui.debug_bounds("capture-activity").unwrap(), activity);
    click(&mut ui, "stop");
    finish_capture(&cx);

    assert!(ui.debug_bounds("Cancelled").is_none());
    assert!(ui.debug_bounds("capture-activity").is_none());
    assert!(ui.debug_bounds("stop").is_none());
    assert!(ui.debug_bounds("magnitude").is_none());
    assert!(ui.debug_bounds("impulse").is_none());
    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().project.status()),
        "Cancelled"
    );
}

#[test]
fn both_plots_identify_the_previous_sweep_until_a_new_one_succeeds() {
    let (cx, window, mut ui) = setup();
    let latest = || cx.read(|cx| window.read(cx).unwrap().project.latest.clone().unwrap());
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    let first = latest();

    click(&mut ui, "capture-sweep");
    let activity = ui.debug_bounds("capture-activity").unwrap();
    let stop = ui.debug_bounds("stop").unwrap();
    assert_eq!(activity.center().x, px(500.));
    assert!(stop.right() < activity.left());
    assert!(activity.right() < ui.debug_bounds("calibration").unwrap().left());
    click(&mut ui, "stop");
    finish_capture(&cx);
    assert!(ui.debug_bounds("capture-activity").is_none());
    assert!(ui.debug_bounds("previous-magnitude").is_some());
    assert!(ui.debug_bounds("previous-impulse").is_some());
    assert!(std::sync::Arc::ptr_eq(&first, &latest()));

    click(&mut ui, "tail");
    ui.simulate_keystrokes("home enter");
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    assert!(cx.read(|cx| window.read(cx).unwrap().project.failed()));
    assert!(ui.debug_bounds("capture-activity").is_none());
    assert!(ui.debug_bounds("capture-error").is_some());
    assert!(ui.debug_bounds("previous-magnitude").is_some());
    assert!(ui.debug_bounds("previous-impulse").is_some());
    assert!(std::sync::Arc::ptr_eq(&first, &latest()));

    click(&mut ui, "tail");
    ui.simulate_keystrokes("end enter");
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    assert!(ui.debug_bounds("Complete").is_none());
    assert!(ui.debug_bounds("capture-activity").is_none());
    assert!(ui.debug_bounds("capture-error").is_none());
    assert!(ui.debug_bounds("previous-magnitude").is_none());
    assert!(ui.debug_bounds("previous-impulse").is_none());
    assert!(!std::sync::Arc::ptr_eq(&first, &latest()));
}

#[test]
fn narrow_plot_keeps_the_previous_sweep_label_in_its_header() {
    let (mut cx, window, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);

    window
        .update(&mut cx, |view, _, cx| {
            let panes = Preset::split(
                "Narrow plot",
                audio_toolkit_tiling::Axis::X,
                [152., 204.],
                |_, _| 152.,
                [
                    Preset::leaf(TileId(0), View::Magnitude),
                    Preset::leaf(TileId(1), View::Capture),
                ],
            );
            view.workspace = Workspace::new(None, [("Measurement", Layout::new(panes, TileId(0)))]);
            cx.notify();
        })
        .unwrap();
    cx.run_until_parked();
    click(&mut ui, "capture-sweep");

    let previous = ui.debug_bounds("previous-magnitude").unwrap();
    let name = ui.debug_bounds("name-magnitude").unwrap();
    let actions = ui.debug_bounds("actions-magnitude").unwrap();
    assert!(previous.size.width >= px(48.));
    assert!(previous.left() >= name.right());
    assert!(previous.right() <= actions.left());
    assert_eq!(previous.center().y, name.center().y);
    click(&mut ui, "stop");
    finish_capture(&cx);
}

#[test]
fn one_click_displays_both_traces_even_at_minimum_size() {
    let (cx, window, mut ui) = setup();
    assert!(ui.debug_bounds("calibration").is_none());

    click(&mut ui, "capture-sweep");
    finish_capture(&cx);

    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().project.status()),
        "Complete"
    );
    for (trace, tile) in [("impulse", "pane-impulse"), ("magnitude", "pane-magnitude")] {
        let bounds = ui.debug_bounds(trace).unwrap();
        assert!(bounds.size.height > px(150.));
        assert_eq!(bounds, ui.debug_bounds(tile).unwrap());
    }
    let calibration = ui.debug_bounds("calibration").unwrap();
    assert!(calibration.top() >= ui.debug_bounds("pane-impulse").unwrap().bottom());
    ui.simulate_mouse_move(calibration.center(), None, Default::default());
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    assert!(ui.debug_bounds("calibration-details").is_some());
}

#[test]
fn plot_ranges_are_local_to_each_layout_and_undoable() {
    let (cx, window, mut ui) = setup();
    let range = || {
        cx.read(|cx| {
            window
                .read(cx)
                .unwrap()
                .workspace
                .layout()
                .active()
                .unwrap()
                .settings
                .range_db
        })
    };

    click(&mut ui, "add-layout");
    ui.simulate_keystrokes("b enter");
    click(&mut ui, "range");
    ui.simulate_keystrokes("end enter");

    assert_eq!(range(), 24.);
    click(&mut ui, "layout-0");
    assert_eq!(range(), 18.);
    click(&mut ui, "layout-1");
    assert_eq!(range(), 24.);
    click(&mut ui, "layout-Undo");
    assert_eq!(range(), 18.);
}

#[test]
fn the_magnitude_cursor_tracks_the_pointer_until_pinned() {
    let (cx, window, mut ui) = setup();
    let plot = ui.debug_bounds("pane-magnitude").unwrap();
    let target = gpui::point(
        plot.left() + plot.size.width * audio_toolkit_plots::frequency_x(500.),
        plot.center().y,
    );
    let frequency = || cx.read(|cx| window.read(cx).unwrap().cursor_hz);

    ui.simulate_click(plot.center(), Default::default());
    ui.simulate_mouse_move(target, None, Default::default());
    assert!((frequency() - 500.).abs() < 5.);

    ui.simulate_click(target, Default::default());
    let pinned = frequency();
    ui.simulate_mouse_move(plot.center(), None, Default::default());
    assert_eq!(frequency(), pinned);
}

#[test]
fn editing_capture_in_a_layout_copy_updates_the_shared_setup() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "add-layout");
    ui.simulate_keystrokes("b enter");
    click(&mut ui, "capture-audio-setup");
    cx.run_until_parked();
    click(&mut ui, "project-rate");
    click(&mut ui, "project-rate-option-1");
    ui.simulate_keystrokes("escape");

    click(&mut ui, "layout-0");
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);

    let rate = cx.read(|cx| {
        window
            .read(cx)
            .unwrap()
            .project
            .latest
            .as_ref()
            .unwrap()
            .source()
            .config()
            .rate_hz
    });
    assert_eq!(rate, 44100);
    assert!(ui.debug_bounds("magnitude").is_some());
    click(&mut ui, "layout-1");
    assert!(ui.debug_bounds("impulse").is_some());
}

fn select_hardware(cx: &TestAppContext, ui: &mut VisualTestContext) {
    click(ui, "capture-audio-setup");
    cx.run_until_parked();
    click(ui, "audio-host");
    click(ui, "audio-host-option-1");
    click(ui, "shared-device");
    click(ui, "shared-device-option-1");
    ui.simulate_keystrokes("escape");
}

#[test]
fn switching_to_hardware_keeps_the_recorded_device_in_the_legend() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);

    select_hardware(&cx, &mut ui);

    cx.read(|cx| {
        let view = window.read(cx).unwrap();
        let measurement = view.project.latest.as_ref().unwrap();
        assert_eq!(
            view.legend_name(measurement, 500.),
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
fn hardware_routing_never_runs_the_fake_sweep() {
    let (cx, window, mut ui) = setup();
    select_hardware(&cx, &mut ui);
    assert!(ui.debug_bounds("shortcut-C").is_none());

    ui.simulate_keystrokes("c");
    click(&mut ui, "output");
    ui.simulate_keystrokes("end enter");
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);

    cx.read(|cx| {
        let project = &window.read(cx).unwrap().project;
        assert!(project.latest.is_none());
        assert_eq!(project.status(), "Idle");
    });
    click(&mut ui, "capture-audio-setup");
    click(&mut ui, "audio-host");
    click(&mut ui, "audio-host-option-0");
    ui.simulate_keystrokes("escape");

    assert!(ui.debug_bounds("shortcut-C").is_some());
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    assert!(ui.debug_bounds("magnitude").is_some());
}

#[test]
fn the_device_chip_and_settings_open_the_same_audio_setup() {
    let (cx, _, mut ui) = setup();
    assert!(ui.debug_bounds("audio-setup").is_none());

    click(&mut ui, "settings");
    click(&mut ui, "Audio device…");
    cx.run_until_parked();
    assert!(ui.debug_bounds("audio-host").is_some());
    ui.simulate_keystrokes("escape");
    assert!(ui.debug_bounds("audio-setup").is_none());

    click(&mut ui, "audio-device");
    assert!(ui.debug_bounds("audio-host").is_some());
    click(&mut ui, "empty-measurement");
    assert!(ui.debug_bounds("audio-setup").is_none());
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
    assert!(ui.debug_bounds("Audio device…").is_some());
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

#[test]
fn unavailable_pair_keeps_both_channel_selectors() {
    let (cx, window, mut ui) = setup();

    click(&mut ui, "audio-device");
    cx.run_until_parked();
    for id in [
        "audio-host",
        "audio-host-option-2",
        "input-device",
        "input-device-option-1",
        "output-device",
        "output-device-option-1",
    ] {
        click(&mut ui, id);
    }
    ui.simulate_keystrokes("escape");
    for id in ["input", "input-option-1", "output", "output-option-1"] {
        click(&mut ui, id);
    }

    assert!(ui.debug_bounds("route-unavailable").is_some());
    let channels = cx.read(|cx| {
        let setup = window.read(cx).unwrap().project.setup;
        (setup.input, setup.output)
    });
    assert_eq!(channels, (1, 1));
}

#[test]
fn changing_rate_rechecks_the_chosen_channel_without_replacing_it() {
    let (cx, _, mut ui) = setup();

    select_hardware(&cx, &mut ui);
    click(&mut ui, "output");
    click(&mut ui, "output-option-8");
    click(&mut ui, "capture-audio-setup");
    click(&mut ui, "project-rate");
    click(&mut ui, "project-rate-option-1");
    ui.simulate_keystrokes("escape");

    assert!(ui.debug_bounds("route-unavailable").is_some());

    click(&mut ui, "output");
    click(&mut ui, "output-option-0");
    assert!(ui.debug_bounds("route-unavailable").is_none());
}

#[test]
fn resizing_dismisses_the_dropdown_but_keeps_the_device() {
    let (cx, window, mut ui) = setup();
    select_hardware(&cx, &mut ui);
    click(&mut ui, "output");

    cx.simulate_window_resize(window.into(), size(px(1100.), px(700.)));
    cx.run_until_parked();

    assert!(ui.debug_bounds("output").is_some());
    assert!(ui.debug_bounds("output-option-1").is_none());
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
        let setup = window.read(cx).unwrap().project.setup;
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
        let setup = window.read(cx).unwrap().project.setup;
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

fn start_delayed_rescan(cx: &mut TestAppContext, window: WindowHandle<MeasurementWorkspace>) {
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
            let setup = view.project.setup;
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
        cx.read(|cx| window.read(cx).unwrap().project.setup.rate_hz()),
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
        cx.read(|cx| window.read(cx).unwrap().project.setup.rate_hz()),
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

    let setup = cx.read(|cx| window.read(cx).unwrap().project.setup);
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
