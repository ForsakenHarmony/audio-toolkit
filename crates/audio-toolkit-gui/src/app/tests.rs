use crate::test_support::setup;
use gpui::{point, px, size, Modifiers, MouseButton};

#[test]
fn tree_and_stacked_plots_share_roles_and_cursor() {
    let (cx, window, mut ui) = setup();
    let b = ui.debug_bounds("trace-4").unwrap().center();
    ui.simulate_click(
        b,
        Modifiers {
            shift: true,
            ..Default::default()
        },
    );
    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().comparison.b()),
        Some(4)
    );
    ui.simulate_click(b, Modifiers::default());
    let pair = || {
        cx.read(|cx| {
            let c = &window.read(cx).unwrap().comparison;
            (c.a(), c.b())
        })
    };
    assert_eq!(pair(), (4, Some(0)));
    let eye = ui.debug_bounds("eye-0").unwrap().center();
    ui.simulate_click(eye, Modifiers::default());
    assert_eq!(pair(), (4, Some(3)));
    let magnitude = ui.debug_bounds("pane-magnitude").unwrap();
    let phase = ui.debug_bounds("pane-phase").unwrap();
    let cursor = point(
        phase.left() + phase.size.width * crate::comparison::frequency_x(1600.),
        phase.center().y,
    );
    ui.simulate_click(magnitude.center(), Modifiers::default());
    assert!(!cx.read(|cx| window.read(cx).unwrap().comparison.pinned));
    ui.simulate_mouse_move(cursor, None, Modifiers::default());
    let hz = cx.read(|cx| window.read(cx).unwrap().comparison.cursor_hz);
    assert!((hz - 1600.).abs() < 10.);
    ui.simulate_click(cursor, Modifiers::default());
    ui.simulate_mouse_move(magnitude.center(), None, Modifiers::default());
    cx.simulate_window_resize(window.into(), size(px(1440.), px(900.)));
    cx.run_until_parked();
    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().comparison.cursor_hz),
        hz
    );
}

#[test]
fn swap_panes_by_picker_and_grip() {
    let (cx, window, mut ui) = setup();
    let original = ui.debug_bounds("grip-magnitude").unwrap();
    let pos = ui.debug_bounds("name-magnitude").unwrap().center();
    ui.simulate_click(pos, Modifiers::default());
    let choice = ui.debug_bounds("pick-phase").unwrap().center();
    ui.simulate_click(choice, Modifiers::default());
    assert_eq!(ui.debug_bounds("grip-phase").unwrap(), original);
    let grip = ui.debug_bounds("grip-magnitude").unwrap().center();
    ui.simulate_mouse_down(grip, MouseButton::Left, Modifiers::default());
    ui.simulate_mouse_move(
        grip + point(px(7.), px(0.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    let dest = ui.debug_bounds("pane-phase").unwrap().center();
    ui.simulate_mouse_move(dest, MouseButton::Left, Modifiers::default());
    ui.simulate_mouse_up(dest, MouseButton::Left, Modifiers::default());
    assert_eq!(ui.debug_bounds("grip-magnitude").unwrap(), original);
    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().comparison.cursor_hz),
        1600.
    );
}

#[test]
fn drag_dividers_across_plots_and_reset_without_moving_the_cursor() {
    let (cx, window, mut ui) = setup();
    let state = || {
        cx.read(|cx| {
            let app = window.read(cx).unwrap();
            let c = &app.comparison;
            (
                app.workspace.layout().focused,
                c.a(),
                c.b(),
                c.pinned,
                c.cursor_hz,
                app.history.back,
            )
        })
    };
    let b = ui.debug_bounds("trace-4").unwrap().center();
    ui.simulate_click(
        b,
        Modifiers {
            shift: true,
            ..Default::default()
        },
    );
    let pinned = state();
    let sidebar = ui.debug_bounds("divider-Sidebar").unwrap();
    assert_eq!(sidebar.size.width, px(7.));
    // Start on the extra hit area inside the Phase plot.
    let start = sidebar.center() + point(px(3.), px(0.));
    let end = start + point(px(100.), px(0.));
    ui.simulate_mouse_down(start, MouseButton::Left, Default::default());
    ui.simulate_mouse_move(end, MouseButton::Left, Default::default());
    ui.simulate_mouse_up(end, MouseButton::Left, Default::default());
    assert_eq!(
        ui.debug_bounds("divider-Sidebar").unwrap().left(),
        sidebar.left() + px(100.)
    );
    assert_eq!(state(), pinned);

    let center = ui.debug_bounds("pane-magnitude").unwrap().center();
    ui.simulate_click(center, Default::default());
    let unpinned = state();
    assert!(!cx.read(|cx| window.read(cx).unwrap().comparison.pinned));
    let response = ui.debug_bounds("divider-Response").unwrap().center();
    ui.simulate_mouse_down(response, MouseButton::Left, Default::default());
    ui.simulate_mouse_move(
        response + point(px(0.), px(10.)),
        MouseButton::Left,
        Default::default(),
    );
    let end = point(response.x, ui.debug_bounds("pane-phase").unwrap().bottom());
    ui.simulate_mouse_move(end, MouseButton::Left, Default::default());
    ui.simulate_mouse_up(end, MouseButton::Left, Default::default());
    let moved = ui.debug_bounds("divider-Response").unwrap().center();
    assert!(moved.y > response.y && moved.y < end.y);
    assert_eq!(state(), unpinned);
    assert!(cx.read(|cx| window.read(cx).unwrap().resize.is_none()));

    ui.simulate_event(gpui::MouseDownEvent {
        button: MouseButton::Left,
        position: moved,
        click_count: 2,
        modifiers: Default::default(),
        first_mouse: false,
    });
    ui.simulate_mouse_up(moved, MouseButton::Left, Default::default());
    assert_eq!(
        ui.debug_bounds("divider-Response").unwrap().center(),
        response
    );
    assert_ne!(ui.debug_bounds("divider-Sidebar").unwrap(), sidebar);
    ui.dispatch_action(crate::chrome::ResetLayout);
    assert_eq!(ui.debug_bounds("divider-Sidebar").unwrap(), sidebar);
    assert_eq!(state(), unpinned);
}
