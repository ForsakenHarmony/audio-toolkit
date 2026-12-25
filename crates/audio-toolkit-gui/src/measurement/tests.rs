mod devices;
mod folders;
mod history;
mod levels;
mod recovery;
mod visibility;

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

fn press_space(ui: &mut VisualTestContext) {
    ui.simulate_keystrokes("space");
    ui.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("space").unwrap(),
    });
}

fn scroll_project(
    cx: &TestAppContext,
    ui: &mut VisualTestContext,
    position: gpui::Point<gpui::Pixels>,
    dy: f32,
) {
    ui.simulate_event(gpui::ScrollEvent {
        position,
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(dy))),
        modifiers: Default::default(),
        touch_phase: gpui::TouchPhase::Moved,
        source: gpui::ScrollSource::Pointer,
    });
    cx.run_until_parked();
}

fn select_44_1_khz(cx: &TestAppContext, ui: &mut VisualTestContext) {
    select_project_rate(cx, ui, "project-rate-option-1");
}

fn select_project_rate(cx: &TestAppContext, ui: &mut VisualTestContext, option: &'static str) {
    click(ui, "audio-device");
    cx.run_until_parked();
    click(ui, "project-rate");
    click(ui, option);
    ui.simulate_keystrokes("escape");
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
        assert!(ui.debug_bounds("add-layout").is_some());
    }
}

#[test]
fn menus_align_with_their_triggers_at_minimum_window_size() {
    let (_cx, _window, mut ui) = setup();

    click(&mut ui, "project-menu");
    let project = ui.debug_bounds("project-menu").unwrap();
    assert_eq!(
        ui.debug_bounds("title-menu").unwrap().left(),
        project.left()
    );
    ui.simulate_keystrokes("escape");

    click(&mut ui, "input");
    let input = ui.debug_bounds("input").unwrap();
    let options = ui.debug_bounds("input-options").unwrap();
    assert_eq!(options.right(), input.right());
    assert!(options.top() >= input.bottom());
    assert!(options.left() >= ui.debug_bounds("pane-capture").unwrap().left());

    click(&mut ui, "input-option-1");
    assert_eq!(ui.debug_bounds("input").unwrap(), input);
}

#[test]
fn tile_actions_and_layout_commands_edit_the_same_layout() {
    let (_cx, _window, mut ui) = single_tile();
    let full = ui.debug_bounds("pane-magnitude").unwrap().size;
    assert!(!ui.update(|window, cx| window.is_action_available(&shell::Undo, cx)));

    click(&mut ui, "actions-magnitude");
    assert!(ui.debug_bounds("Maximize tile").is_none());
    click(&mut ui, "Duplicate to right");
    assert!(ui.debug_bounds("pane-magnitude").unwrap().size.width < full.width);

    click(&mut ui, "actions-magnitude");
    click(&mut ui, "Maximize tile");
    assert_eq!(ui.debug_bounds("pane-magnitude").unwrap().size, full);
    ui.simulate_keystrokes("escape");
    assert!(ui.debug_bounds("pane-magnitude").unwrap().size.width < full.width);

    assert!(ui.update(|window, cx| window.is_action_available(&shell::Undo, cx)));
    ui.dispatch_action(shell::ResetLayout);
    assert_eq!(ui.debug_bounds("pane-magnitude").unwrap().size, full);
    ui.dispatch_action(shell::Undo);
    assert!(ui.debug_bounds("pane-magnitude").unwrap().size.width < full.width);
    ui.simulate_keystrokes("ctrl-z");
    assert_eq!(ui.debug_bounds("pane-magnitude").unwrap().size, full);
    assert!(!ui.update(|window, cx| window.is_action_available(&shell::Undo, cx)));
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
fn settings_only_offer_relevant_shortcuts_and_stay_open_across_resizes() {
    let (cx, window, mut ui) = setup();

    click(&mut ui, "settings");
    assert!(ui.debug_bounds("Minor frequency lines").is_none());
    assert!(ui.debug_bounds("shortcut-C").is_some());
    click(&mut ui, "Status bar shortcuts");
    assert!(ui.debug_bounds("shortcut-C").is_none());

    cx.simulate_window_resize(window.into(), size(px(1100.), px(700.)));
    cx.run_until_parked();

    assert!(ui.debug_bounds("Status bar shortcuts").is_some());
    ui.simulate_keystrokes("escape");
    assert!(ui.debug_bounds("Status bar shortcuts").is_none());
    ui.simulate_keystrokes("enter");
    ui.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("enter").unwrap(),
    });
    assert!(ui.debug_bounds("Status bar shortcuts").is_some());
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
    ui.dispatch_action(shell::Undo);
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
        cx.read(|cx| window.read(cx).unwrap().project.setup().input),
        1
    );

    click(&mut ui, "peak");
    for (key, expected) in [("home", -60.), ("end", -6.)] {
        ui.simulate_keystrokes(key);

        assert_eq!(
            cx.read(|cx| window.read(cx).unwrap().project.setup().sweep.peak_dbfs),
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

    ui.simulate_keystrokes("shift-tab enter");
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

    assert_eq!(
        ui.debug_bounds("Sweep cancelled").unwrap().center().x,
        activity.center().x
    );
    assert!(ui.debug_bounds("capture-error").is_none());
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
fn cancellation_keeps_the_plots_but_a_truncated_sweep_selects_its_own_recording() {
    let (cx, window, mut ui) = setup();
    let selected = || {
        cx.read(|cx| {
            window
                .read(cx)
                .unwrap()
                .project
                .measurement()
                .cloned()
                .unwrap()
        })
    };
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    let first = selected();

    click(&mut ui, "capture-sweep");
    let activity = ui.debug_bounds("capture-activity").unwrap();
    let stop = ui.debug_bounds("stop").unwrap();
    assert_eq!(activity.center().x, px(500.));
    assert!(stop.right() < activity.left());
    assert!(activity.right() < ui.debug_bounds("calibration").unwrap().left());
    click(&mut ui, "stop");
    finish_capture(&cx);
    assert!(ui.debug_bounds("capture-activity").is_none());
    assert!(ui.debug_bounds("magnitude-sweep-1").is_some());
    assert!(ui.debug_bounds("impulse-sweep-1").is_some());
    assert!(std::sync::Arc::ptr_eq(&first, &selected()));

    click(&mut ui, "tail");
    ui.simulate_keystrokes("home enter");
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    assert!(cx.read(|cx| window
        .read(cx)
        .unwrap()
        .project
        .selected()
        .unwrap()
        .error()
        .is_some()));
    assert!(ui.debug_bounds("capture-activity").is_none());
    assert!(ui.debug_bounds("analysis-error").is_some());
    assert!(ui.debug_bounds("calibration").is_some());
    assert!(ui.debug_bounds("retry-analysis").is_none());
    assert!(ui.debug_bounds("empty-measurement").is_none());
    assert!(ui.debug_bounds("magnitude-sweep-1").is_some());
    assert!(ui.debug_bounds("impulse-sweep-1").is_some());

    click(&mut ui, "sweep-1");
    assert!(std::sync::Arc::ptr_eq(&first, &selected()));
    assert!(ui.debug_bounds("analysis-error").is_none());

    click(&mut ui, "tail");
    ui.simulate_keystrokes("end enter");
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);
    assert!(ui.debug_bounds("Complete").is_none());
    assert!(ui.debug_bounds("capture-activity").is_none());
    assert!(ui.debug_bounds("capture-error").is_none());
    assert!(ui.debug_bounds("magnitude-sweep-3").is_some());
    assert!(ui.debug_bounds("impulse-sweep-3").is_some());
    assert!(!std::sync::Arc::ptr_eq(&first, &selected()));
    assert!(ui.debug_bounds("sweep-3").is_some());
    click(&mut ui, "sweep-2");
    assert!(ui.debug_bounds("analysis-error").is_some());
    assert!(ui.debug_bounds("calibration").is_some());
    assert!(ui.debug_bounds("5 ms").is_some());
}

fn narrow_plot(cx: &mut TestAppContext, window: WindowHandle<MeasurementWorkspace>) {
    window
        .update(cx, |view, _, cx| {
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
}

#[test]
fn narrow_plot_keeps_the_previous_sweep_label_in_its_header() {
    let (mut cx, window, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);

    narrow_plot(&mut cx, window);
    click(&mut ui, "capture-sweep");

    let previous = ui.debug_bounds("magnitude-sweep-1").unwrap();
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

    ui.simulate_scale_factor_change(1.25);
    cx.run_until_parked();

    let calibration = ui.debug_bounds("calibration").unwrap();
    assert!(calibration.top() >= ui.debug_bounds("pane-impulse").unwrap().bottom());
    ui.simulate_mouse_move(calibration.center(), None, Default::default());
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();

    let tooltip = ui.debug_bounds("calibration-details").unwrap();
    assert!(
        (tooltip.right() - calibration.center().x).abs() <= px(2.),
        "{tooltip:?} {calibration:?}"
    );
    assert!(tooltip.bottom() <= calibration.center().y);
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
    click(&mut ui, "project-menu");
    click(&mut ui, "Undo layout change");
    assert_eq!(range(), 18.);
    click(&mut ui, "layout-0");
    assert!(!ui.update(|window, cx| window.is_action_available(&shell::Redo, cx)));
    click(&mut ui, "layout-1");
    ui.dispatch_action(shell::Redo);
    assert_eq!(range(), 24.);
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
            .measurement()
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

#[test]
fn the_painted_cursor_follows_clicks_across_display_scales() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "capture-sweep");
    finish_capture(&cx);

    for option in [
        "interface-scale-option-0",
        "interface-scale-option-1",
        "interface-scale-option-3",
    ] {
        click(&mut ui, "settings");
        click(&mut ui, "interface-scale");
        click(&mut ui, option);
        click(&mut ui, "settings-done");
        for size in [shell::minimum_window_size(), shell::default_window_size()] {
            cx.simulate_window_resize(window.into(), size);
            cx.run_until_parked();
            for scale in [1., 1.25, 1.5, 2.] {
                ui.simulate_scale_factor_change(scale);
                cx.run_until_parked();
                let plot = ui.debug_bounds("magnitude").unwrap();
                for offset in [61., 61.5] {
                    let target = gpui::point(plot.right().round() - px(offset), plot.center().y);

                    ui.simulate_click(target, Default::default());

                    let cursor = ui
                        .update(|window, _| cursor_x(window.painted_scene()).expect("cursor dash"));
                    let expected = target.x.scale(scale).0;
                    assert!(
                        (cursor - expected).abs() <= 1.,
                        "{option} {scale}x at {size:?}: {cursor} vs {expected}"
                    );
                }
            }
        }
    }
}

fn cursor_x(scene: &gpui::Scene) -> Option<f32> {
    let color = gpui::rgba(audio_toolkit_theme::THEME.plot.cursor_rgba).into();
    find_quad(scene, |q| {
        q.background.as_solid() == Some(color) && q.bounds.size.width.0 >= 1.
    })
    .map(|q| q.bounds.center().x.0)
}

// GPUI may put a pane with rounded corners in its own layer.
fn find_quad(
    scene: &gpui::Scene,
    matches: impl Fn(&gpui::Quad) -> bool + Copy,
) -> Option<&gpui::Quad> {
    scene.quads.iter().find(|q| matches(q)).or_else(|| {
        scene
            .layers
            .frames
            .iter()
            .find_map(|layer| find_quad(layer.content.scene()?, matches))
    })
}

#[test]
fn tile_menus_follow_the_header_when_a_display_move_changes_the_viewport() {
    for trigger in ["actions-impulse", "name-impulse"] {
        let (cx, window, mut ui) = setup();
        click(&mut ui, trigger);

        let scale = 1.25;
        ui.simulate_scale_factor_change(scale);
        cx.simulate_window_resize(window.into(), shell::default_window_size());
        cx.run_until_parked();

        let button = ui.debug_bounds(trigger).unwrap();
        let popup = ui.debug_bounds("popup-menu").unwrap();
        let button = button.to_device_pixels(scale);
        let popup = popup.to_device_pixels(scale);
        let gap = if trigger == "actions-impulse" {
            popup.right() - button.right()
        } else {
            popup.left() - button.left()
        };
        assert!(gap.0.abs() <= 1, "{button:?} {popup:?}");
        assert!((0..=4).contains(&(popup.top() - button.bottom()).0));
        ui.simulate_keystrokes("escape");
        assert!(ui.debug_bounds("popup-menu").is_none());
    }
}

#[test]
fn a_narrower_display_keeps_an_open_range_usable_and_restores_shortcuts() {
    let (cx, window, mut ui) = setup();
    cx.simulate_window_resize(window.into(), size(px(1600.), px(900.)));
    cx.run_until_parked();
    for _ in 0..2 {
        click(&mut ui, "actions-magnitude");
        click(&mut ui, "Duplicate to right");
    }
    click(&mut ui, "range");

    ui.simulate_scale_factor_change(1.25);
    cx.simulate_window_resize(window.into(), size(px(1300.), px(800.)));
    cx.run_until_parked();

    assert!(ui.debug_bounds("pane-magnitude").unwrap().size.width <= px(215.));
    assert!(ui.debug_bounds("range-options").is_some());
    ui.simulate_keystrokes("escape c");
    assert!(ui.debug_bounds("range-options").is_none());
    assert!(cx.read(|cx| window.read(cx).unwrap().project.busy()));
}

#[test]
fn the_divider_stays_under_the_pointer_on_a_smaller_display() {
    let (cx, window, mut ui) = setup();
    cx.simulate_window_resize(window.into(), shell::default_window_size());
    cx.run_until_parked();
    let start = ui.debug_bounds("divider-Project").unwrap().center();
    let end = start + gpui::point(px(100.), px(0.));
    ui.simulate_mouse_down(start, gpui::MouseButton::Left, Default::default());

    ui.simulate_scale_factor_change(1.25);
    cx.simulate_window_resize(window.into(), shell::minimum_window_size());
    cx.run_until_parked();
    ui.simulate_mouse_move(end, gpui::MouseButton::Left, Default::default());
    ui.simulate_mouse_up(end, gpui::MouseButton::Left, Default::default());

    let divider = ui.debug_bounds("divider-Project").unwrap();
    assert!(
        (divider.center().x - end.x).abs() <= px(1.),
        "{divider:?} vs {end:?}"
    );
    ui.simulate_keystrokes("ctrl-z");
    assert!(!cx.read(|cx| window.read(cx).unwrap().workspace.tiling().can_undo()));
}

#[test]
fn playback_peak_uses_the_moved_track_during_a_drag() {
    let (cx, window, mut ui) = setup();
    let start = ui.debug_bounds("peak").unwrap().center();
    ui.simulate_mouse_down(start, gpui::MouseButton::Left, Default::default());

    ui.simulate_scale_factor_change(1.25);
    cx.simulate_window_resize(window.into(), shell::default_window_size());
    cx.run_until_parked();
    let midpoint = ui.debug_bounds("peak").unwrap().center();
    ui.simulate_mouse_move(midpoint, gpui::MouseButton::Left, Default::default());
    ui.simulate_mouse_up(midpoint, gpui::MouseButton::Left, Default::default());

    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().project.setup().sweep.peak_dbfs),
        -33.
    );
}

#[test]
fn settings_scale_survives_display_changes_and_keeps_stop_reachable() {
    let (cx, _, mut ui) = setup();
    let width = ui.debug_bounds("settings").unwrap().size.width;
    click(&mut ui, "settings");
    click(&mut ui, "interface-scale");
    click(&mut ui, "interface-scale-option-4");

    let enlarged = ui.debug_bounds("settings").unwrap().size.width;
    assert!((enlarged - width * 1.5).abs() <= px(1.));
    ui.simulate_scale_factor_change(1.25);
    cx.run_until_parked();
    assert!((ui.debug_bounds("settings").unwrap().size.width - enlarged).abs() <= px(1.));
    assert_eq!(ui.update(|w, _| w.scale_factor()), 1.25);

    click(&mut ui, "settings-done");
    let routing = ui.debug_bounds("capture-routing").unwrap();
    let output = ui.debug_bounds("output").unwrap();
    assert!(output.right() <= routing.right(), "{output:?} {routing:?}");
    click(&mut ui, "capture-sweep");
    click(&mut ui, "stop");
    finish_capture(&cx);
    assert!(ui.debug_bounds("stop").is_none());
}

#[test]
fn settings_tabs_keep_keyboard_focus_when_switching_pages() {
    let (cx, _, mut ui) = setup();
    click(&mut ui, "settings");
    ui.simulate_keystrokes("tab right");
    cx.run_until_parked();
    assert!(ui.debug_bounds("audio-host").is_some());
    ui.simulate_keystrokes("left");
    assert!(ui.debug_bounds("interface-scale").is_some());

    ui.simulate_keystrokes("right tab down");
    assert!(ui.debug_bounds("audio-host-option-0").is_some());
}

fn copy_project_to(ui: &mut VisualTestContext, target: &'static str) {
    let copy = gpui::Modifiers {
        alt: true,
        ..Default::default()
    };
    let left = gpui::MouseButton::Left;
    let start = ui.debug_bounds("grip-project").unwrap().center();
    ui.simulate_mouse_down(start, left, copy);
    ui.simulate_mouse_move(start + gpui::point(px(12.), px(0.)), left, copy);
    let end = ui.debug_bounds(target).unwrap().center();
    ui.simulate_mouse_move(end, left, copy);
    ui.simulate_mouse_up(end, left, copy);
}

#[test]
fn zoomed_docking_preserves_room_for_both_plots() {
    let (cx, window, mut ui) = setup();
    for id in [
        "settings",
        "interface-scale",
        "interface-scale-option-4",
        "settings-done",
    ] {
        click(&mut ui, id);
    }
    for _ in 0..2 {
        copy_project_to(&mut ui, "dock-Outer(Left)");
        let impulse = ui.debug_bounds("pane-impulse").unwrap();
        // The zero line spans the whole impulse plot, even without a recording.
        assert!(
            ui.update(|window, _| {
                let color = gpui::rgb(audio_toolkit_theme::THEME.colors.outline).into();
                let scale = window.scale_factor();
                find_quad(window.painted_scene(), |q| {
                    q.background.as_solid() == Some(color)
                        && q.bounds.size.width.0 >= 80. * 1.5 * scale
                        && q.bounds.center().y.0 > impulse.top().scale(scale).0
                        && q.bounds.center().y.0 < impulse.bottom().scale(scale).0
                })
                .is_some()
            }),
            "Impulse bounds {impulse:?}"
        );
    }

    let routing = ui.debug_bounds("capture-routing").unwrap();
    for (id, option) in [
        ("input", "input-option-0"),
        ("output", "output-option-0"),
        ("capture-audio-setup", "project-rate"),
    ] {
        let control = ui.debug_bounds(id).unwrap();
        assert!(
            control.size.width > px(50.) && control.right() <= routing.right(),
            "{id} {control:?} {routing:?}"
        );
        click(&mut ui, id);
        assert!(ui.debug_bounds(option).is_some(), "{id}");
        ui.simulate_keystrokes("escape");
    }
    let start = ui.debug_bounds("divider-Controls").unwrap().center();
    drag_controls(&mut ui, -10.);
    assert!(ui.debug_bounds("divider-Controls").unwrap().center().x < start.x);
    let peak = ui.debug_bounds("peak").unwrap();
    assert!(peak.size.width > px(40.), "{peak:?}");
    click(&mut ui, "peak");
    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().project.setup().sweep.peak_dbfs),
        -33.
    );
}

#[test]
fn short_impulse_copies_both_paint_their_zero_line() {
    let (_, _, mut ui) = setup();
    for id in [
        "settings",
        "interface-scale",
        "interface-scale-option-4",
        "settings-done",
        "actions-impulse",
        "Duplicate below",
    ] {
        click(&mut ui, id);
    }
    let pane = ui.debug_bounds("pane-impulse").unwrap();
    ui.update(|window, _| {
        let color = gpui::rgb(audio_toolkit_theme::THEME.colors.outline).into();
        let scale = window.scale_factor();
        let above = |y: f32| {
            find_quad(window.painted_scene(), |q| {
                q.background.as_solid() == Some(color)
                    && (q.bounds.size.width.0 - pane.size.width.scale(scale).0).abs() < 2.
                    && (q.bounds.center().y.0 - y * scale).abs()
                        < pane.size.height.scale(scale).0 * 0.4
            })
            .is_some()
        };
        let lower = f32::from(pane.center().y);
        assert!(above(lower));
        assert!(above(lower - f32::from(pane.size.height) - GUTTER * 1.5));
    });
}

#[test]
fn settings_wraps_tab_in_both_directions() {
    let (_, _, mut ui) = setup();
    click(&mut ui, "settings");
    ui.simulate_keystrokes("tab shift-tab");
    assert!(ui.debug_bounds("settings-dialog").is_some());
    ui.simulate_keystrokes("tab right");
    assert!(ui.debug_bounds("audio-host").is_some());
}

fn drag_controls(ui: &mut VisualTestContext, delta: f32) {
    let start = ui.debug_bounds("divider-Controls").unwrap().center();
    let end = start + gpui::point(px(delta), px(0.));
    let button = gpui::MouseButton::Left;
    ui.simulate_mouse_down(start, button, Default::default());
    ui.simulate_mouse_move(end, button, Default::default());
    ui.simulate_mouse_up(end, button, Default::default());
}

#[test]
fn resizing_keeps_the_regular_plot_minimum_when_both_panes_fit() {
    let (cx, window, mut ui) = setup();
    cx.simulate_window_resize(window.into(), shell::default_window_size());
    cx.run_until_parked();
    drag_controls(&mut ui, -1000.);

    for width in [1440., 1200., 1000.] {
        cx.simulate_window_resize(window.into(), size(px(width), px(900.)));
        cx.run_until_parked();
        let plot = ui.debug_bounds("pane-magnitude").unwrap();
        assert_eq!(plot.size.width, px(350.), "width {width}");
    }
}

#[test]
fn a_moved_controls_divider_preserves_capture_at_high_zoom() {
    let (cx, window, mut ui) = setup();
    drag_controls(&mut ui, -5.);
    for id in [
        "settings",
        "interface-scale",
        "interface-scale-option-4",
        "settings-done",
    ] {
        click(&mut ui, id);
    }

    let capture = ui.debug_bounds("pane-capture").unwrap();
    assert!(capture.size.width >= px(204. * 1.5) - px(1.), "{capture:?}");
    drag_controls(&mut ui, -30.);
    assert!(ui.debug_bounds("pane-capture").unwrap().size.width > capture.size.width);

    drag_controls(&mut ui, -180.);
    let resize = |ui: &mut VisualTestContext, width| {
        cx.simulate_window_resize(window.into(), size(px(width), px(610.)));
        cx.run_until_parked();
        ui.debug_bounds("pane-capture").unwrap().size.width
    };
    let before = resize(&mut ui, 1154.);
    let after = resize(&mut ui, 1155.);
    assert!((after - before).abs() <= px(2.), "{before:?} to {after:?}");
    assert_eq!(resize(&mut ui, 1154.), before);
}

#[test]
fn docking_on_controls_uses_the_new_split_minimum_after_zoom() {
    let (cx, window, mut ui) = setup();
    cx.simulate_window_resize(window.into(), shell::default_window_size());
    cx.run_until_parked();
    drag_controls(&mut ui, -1000.);

    copy_project_to(&mut ui, "divider-Controls");
    assert!(ui.debug_bounds("pane-magnitude").unwrap().size.width < px(350.));

    for id in [
        "settings",
        "interface-scale",
        "interface-scale-option-4",
        "settings-done",
    ] {
        click(&mut ui, id);
    }
    cx.simulate_window_resize(window.into(), size(px(1200.), px(900.)));
    cx.run_until_parked();

    let plot = ui.debug_bounds("pane-magnitude").unwrap();
    assert_eq!(plot.size.width, px(152. * 1.5));
}

#[test]
fn settings_shortcut_replaces_audio_dropdown_and_preserves_a_running_sweep() {
    let (cx, _, mut ui) = setup();
    let shortcut = if cfg!(target_os = "macos") {
        "cmd-,"
    } else {
        "ctrl-,"
    };
    click(&mut ui, "audio-device");
    cx.run_until_parked();
    click(&mut ui, "project-rate");
    ui.simulate_keystrokes(shortcut);
    assert!(ui.debug_bounds("project-rate-option-1").is_none());
    assert!(ui.debug_bounds("interface-scale").is_some());
    click(&mut ui, "settings-audio");
    ui.simulate_keystrokes(shortcut);
    assert!(ui.debug_bounds("project-rate").is_some());
    assert!(ui.debug_bounds("project-rate-option-1").is_none());
    ui.simulate_keystrokes("escape");

    click(&mut ui, "capture-sweep");
    ui.simulate_keystrokes(shortcut);
    assert!(ui.debug_bounds("settings-dialog").is_some());
    ui.simulate_keystrokes("escape");
    assert!(ui.debug_bounds("settings-dialog").is_none());
    click(&mut ui, "stop");
    finish_capture(&cx);
}

#[test]
fn layout_redo_restores_a_split_and_a_new_edit_discards_redo() {
    let (_, _, mut ui) = single_tile();
    let full = ui.debug_bounds("pane-magnitude").unwrap().size;
    click(&mut ui, "actions-magnitude");
    click(&mut ui, "Duplicate to right");
    let split = ui.debug_bounds("pane-magnitude").unwrap().size;
    let redo = if cfg!(target_os = "macos") {
        "cmd-shift-z"
    } else {
        "ctrl-y"
    };
    ui.simulate_keystrokes("ctrl-z");
    assert_eq!(ui.debug_bounds("pane-magnitude").unwrap().size, full);
    ui.simulate_keystrokes(redo);
    assert_eq!(ui.debug_bounds("pane-magnitude").unwrap().size, split);
    ui.simulate_keystrokes("ctrl-z");
    click(&mut ui, "actions-magnitude");
    click(&mut ui, "Close tile");
    ui.simulate_keystrokes(redo);
    assert!(ui.debug_bounds("pane-magnitude").is_none());
}
