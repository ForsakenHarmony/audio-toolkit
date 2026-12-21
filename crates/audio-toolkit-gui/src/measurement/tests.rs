use super::*;
use audio_toolkit_tiling::{GUTTER, TILE_HEADER_HEIGHT};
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

#[test]
fn one_empty_tile_fits_between_the_title_bar_and_footer() {
    let (cx, window, mut ui) = setup();

    for (w, h) in [(1000., 610.), (1100., 700.), (1440., 900.)] {
        cx.simulate_window_resize(window.into(), size(px(w), px(h)));
        cx.run_until_parked();
        ui.simulate_keystrokes("c space");

        let tile = ui.debug_bounds("pane-measurements").unwrap();
        let body = ui.debug_bounds("empty-measurement").unwrap();
        assert_eq!(tile.top(), px(shell::TITLE_BAR_HEIGHT));
        assert_eq!(tile.bottom(), px(h - shell::FOOTER_HEIGHT));
        assert_eq!(tile.size.width, px(w - 2. * GUTTER));
        assert_eq!(body.top(), tile.top() + px(TILE_HEADER_HEIGHT));
        assert_eq!(body.bottom(), tile.bottom());
        assert!(ui.debug_bounds("settings").unwrap().bottom() <= tile.top());
        assert!(ui.debug_bounds("layout-Reset").unwrap().top() >= tile.bottom());
        assert!(ui.debug_bounds("capture").is_none());
        assert!(ui.debug_bounds("add-layout").is_some());
    }
}

#[test]
fn tile_actions_and_footer_edit_the_same_layout() {
    let (_cx, _window, mut ui) = setup();
    let full = ui.debug_bounds("pane-measurements").unwrap().size;

    click(&mut ui, "actions-measurements");
    assert!(ui.debug_bounds("Maximize tile").is_none());
    click(&mut ui, "Duplicate to right");
    assert!(ui.debug_bounds("pane-measurements").unwrap().size.width < full.width);

    click(&mut ui, "actions-measurements");
    click(&mut ui, "Maximize tile");
    assert_eq!(ui.debug_bounds("pane-measurements").unwrap().size, full);
    ui.simulate_keystrokes("escape");
    assert!(ui.debug_bounds("pane-measurements").unwrap().size.width < full.width);

    click(&mut ui, "layout-Reset");
    assert_eq!(ui.debug_bounds("pane-measurements").unwrap().size, full);
    click(&mut ui, "layout-Undo");
    assert!(ui.debug_bounds("pane-measurements").unwrap().size.width < full.width);
    ui.simulate_keystrokes("ctrl-z");
    assert_eq!(ui.debug_bounds("pane-measurements").unwrap().size, full);
}

#[test]
fn closing_the_last_tile_offers_only_measurements() {
    let (_cx, _window, mut ui) = setup();

    click(&mut ui, "actions-measurements");
    click(&mut ui, "Close tile");

    assert!(ui.debug_bounds("empty-measurement").is_none());
    assert!(ui.debug_bounds("add-transport").is_none());
    click(&mut ui, "add-measurements");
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

    let (cx, window, mut ui) = setup();
    let grip = ui.debug_bounds("grip-measurements").unwrap().center();
    let pane = ui.debug_bounds("pane-measurements").unwrap();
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

    assert!(ui.debug_bounds("pane-measurements").unwrap().size.width < pane.size.width);
    click(&mut ui, "layout-Undo");
    assert_eq!(ui.debug_bounds("pane-measurements").unwrap(), pane);
}

#[test]
fn the_only_tile_type_is_selectable_without_an_undo_step() {
    let (cx, window, mut ui) = setup();

    click(&mut ui, "name-measurements");
    click(&mut ui, "pick-measurements");

    assert!(ui.debug_bounds("pick-measurements").is_none());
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
    let (_cx, _window, mut ui) = setup();
    let full = ui.debug_bounds("pane-measurements").unwrap().size;
    click(&mut ui, "actions-measurements");
    click(&mut ui, "Duplicate to right");
    let split = ui.debug_bounds("pane-measurements").unwrap().size;

    click(&mut ui, "add-layout");
    ui.simulate_keystrokes("escape");
    assert!(ui.debug_bounds("layout-1").is_none());
    click(&mut ui, "add-layout");
    ui.simulate_keystrokes("s p l i t enter");
    click(&mut ui, "actions-measurements");
    click(&mut ui, "Close tile");
    assert_eq!(ui.debug_bounds("pane-measurements").unwrap().size, full);

    click(&mut ui, "layout-0");
    assert_eq!(ui.debug_bounds("pane-measurements").unwrap().size, split);
    ui.simulate_keystrokes("ctrl-z");
    assert_eq!(ui.debug_bounds("pane-measurements").unwrap().size, full);
    ui.simulate_keystrokes("right");
    click(&mut ui, "project-menu");
    click(&mut ui, "Reset layout");
    assert_eq!(ui.debug_bounds("pane-measurements").unwrap().size, split);

    click(&mut ui, "project-menu");
    click(&mut ui, "Remove layout");
    assert!(ui.debug_bounds("layout-1").is_none());
    assert_eq!(ui.debug_bounds("pane-measurements").unwrap().size, full);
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
