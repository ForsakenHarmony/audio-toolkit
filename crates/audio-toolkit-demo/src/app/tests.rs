use crate::{
    layout::{viewport, Pane},
    test_support::{click, setup},
};
use gpui::{point, px, size, Modifiers, MouseButton};

#[test]
fn tab_reveals_nested_trace_controls() {
    let (cx, window, mut ui) = setup();
    cx.simulate_window_resize(window.into(), size(px(1000.), px(610.)));
    cx.run_until_parked();
    click(&mut ui, "eye-0");
    for _ in 1..crate::demo::TRACES.len() {
        ui.simulate_keystrokes("tab");
    }

    let tile = ui.debug_bounds("pane-project").unwrap();
    let eye = ui.debug_bounds("eye-10").unwrap();
    assert!(eye.bottom() <= tile.bottom() - px(21.), "{tile:?} {eye:?}");

    for _ in 1..crate::demo::TRACES.len() {
        ui.simulate_keystrokes("shift-tab");
    }
    let first = ui.debug_bounds("eye-0").unwrap();
    assert!(
        first.top() >= tile.top() + px(audio_toolkit_tiling::TILE_HEADER_HEIGHT + 18.),
        "{tile:?} {first:?}"
    );

    ui.simulate_keystrokes("c");
    assert!(tile.contains(&ui.debug_bounds("eye-11").unwrap().center()));
    ui.simulate_keystrokes("space");
    ui.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("space").unwrap(),
    });
    assert!(cx.read(|cx| window.read(cx).unwrap().transport.paused));
}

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

    ui.simulate_scale_factor_change(1.5);
    cx.run_until_parked();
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
fn picker_changes_one_view_and_actions_address_the_clicked_copy() {
    let (cx, window, mut ui) = setup();
    let original = cx.read(|cx| {
        window
            .read(cx)
            .unwrap()
            .workspace
            .layout()
            .geometry(viewport(1100., 700.))
            .panes
            .into_iter()
            .find(|(t, _)| t.pane == Pane::Phase)
            .unwrap()
    });
    let first = ui.debug_bounds("actions-magnitude").unwrap();
    let count = || {
        cx.read(|cx| {
            window
                .read(cx)
                .unwrap()
                .workspace
                .layout()
                .geometry(viewport(1100., 700.))
                .panes
                .iter()
                .filter(|(t, _)| t.pane == Pane::Phase)
                .count()
        })
    };
    click(&mut ui, "name-magnitude");
    click(&mut ui, "pick-phase");
    assert_eq!(count(), 2);
    ui.simulate_click(first.center(), Default::default());
    click(&mut ui, "Duplicate below");
    assert_eq!(count(), 3);
    ui.simulate_click(first.center(), Default::default());
    click(&mut ui, "Close tile");
    assert_eq!(count(), 2);
    assert!(cx.read(|cx| window
        .read(cx)
        .unwrap()
        .workspace
        .layout()
        .geometry(viewport(1100., 700.))
        .panes
        .contains(&original)));
    ui.dispatch_action(crate::chrome::UndoLayout);
    assert_eq!(count(), 3);
    ui.dispatch_action(crate::chrome::ResetLayout);
    assert_eq!(count(), 1);
}

#[test]
fn actions_menu_and_header_zoom_do_not_shift_controls() {
    let (cx, window, mut ui) = setup();
    let max = || {
        cx.read(|cx| {
            window
                .read(cx)
                .unwrap()
                .workspace
                .layout()
                .maximized()
                .is_some()
        })
    };
    let range = ui.debug_bounds("range").unwrap();
    click(&mut ui, "actions-magnitude");
    assert_eq!(range, ui.debug_bounds("range").unwrap());
    click(&mut ui, "Maximize tile");
    assert!(max());
    click(&mut ui, "actions-magnitude");
    ui.simulate_keystrokes("escape");
    assert!(max());
    assert!(ui.debug_bounds("Restore tile").is_none());
    ui.simulate_event(gpui::KeyDownEvent {
        keystroke: gpui::Keystroke::parse("escape").unwrap(),
        is_held: true,
        prefer_character_input: false,
    });
    assert!(max());
    ui.simulate_keystrokes("escape");
    assert!(!max());
    let grip = ui.debug_bounds("grip-magnitude").unwrap().center();
    ui.simulate_mouse_down(grip, MouseButton::Right, Default::default());
    ui.simulate_mouse_up(grip, MouseButton::Right, Default::default());
    ui.simulate_keystrokes("home enter");
    assert!(max());
    let grip = ui.debug_bounds("grip-magnitude").unwrap().center();
    ui.simulate_event(gpui::MouseDownEvent {
        button: MouseButton::Left,
        position: grip,
        click_count: 2,
        modifiers: Default::default(),
        first_mouse: false,
    });
    ui.simulate_mouse_up(grip, MouseButton::Left, Default::default());
    assert!(!max());
}

#[test]
fn drag_to_workspace_rail_and_alt_copy_and_cancel() {
    let (cx, window, mut ui) = setup();
    let tiles = || {
        cx.read(|cx| {
            window
                .read(cx)
                .unwrap()
                .workspace
                .layout()
                .geometry(viewport(1100., 700.))
                .panes
                .len()
        })
    };
    let original = tiles();
    for (copy, cancel) in [(false, true), (false, false), (true, false)] {
        let grip = ui.debug_bounds("grip-phase").unwrap().center();
        let modifiers = Modifiers {
            alt: copy,
            ..Default::default()
        };
        ui.simulate_mouse_down(grip, MouseButton::Left, modifiers);
        ui.simulate_mouse_move(grip + point(px(7.), px(0.)), MouseButton::Left, modifiers);
        let dest = ui.debug_bounds("dock-Outer(Left)").unwrap().center();
        ui.simulate_mouse_move(dest, MouseButton::Left, modifiers);
        if cancel {
            ui.simulate_keystrokes("escape");
        }
        ui.simulate_mouse_up(dest, MouseButton::Left, modifiers);
        assert!(ui.debug_bounds("dock-Outer(Left)").is_none());
        assert_eq!(tiles(), original + usize::from(copy));
        let active = cx.read(|cx| {
            let layout = window.read(cx).unwrap().workspace.layout();
            layout
                .geometry(viewport(1100., 700.))
                .panes
                .into_iter()
                .find(|(tile, _)| Some(tile.id) == layout.focused())
                .unwrap()
        });
        assert_eq!(active.0.pane, Pane::Phase, "copy={copy} cancel={cancel}");
        assert_eq!(
            active.1.x == 0.,
            !cancel,
            "copy={copy} cancel={cancel} active={active:?}"
        );
    }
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
                app.workspace.layout().focused(),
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
    let initial_size = size(px(1100.), px(702.));
    cx.simulate_window_resize(window.into(), initial_size);
    cx.run_until_parked();
    let pinned = state();
    let sidebar = ui.debug_bounds("divider-Sidebar").unwrap();
    assert_eq!(sidebar.size.width, px(7.));
    // Start on the extra hit area inside the Phase plot.
    let start = sidebar.center() + point(px(3.), px(0.));
    let end = start + point(px(100.), px(0.));

    ui.simulate_mouse_down(start, MouseButton::Left, Default::default());
    let scale = 1.25;
    ui.simulate_scale_factor_change(scale);
    let rounded = initial_size.to_device_pixels(scale).to_pixels(scale);
    cx.simulate_window_resize(window.into(), rounded);
    cx.run_until_parked();
    ui.simulate_mouse_move(end, MouseButton::Left, Default::default());
    ui.simulate_mouse_up(end, MouseButton::Left, Default::default());

    let moved = ui.debug_bounds("divider-Sidebar").unwrap().left();
    assert!((moved - sidebar.left() - px(100.)).abs() <= px(1. / scale));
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
    assert!(cx.read(|cx| !window.read(cx).unwrap().workspace.tiling().dragging()));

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

    ui.simulate_scale_factor_change(2.);
    cx.simulate_window_resize(window.into(), initial_size);
    cx.run_until_parked();

    assert_ne!(ui.debug_bounds("divider-Sidebar").unwrap(), sidebar);
    ui.dispatch_action(crate::chrome::ResetLayout);
    assert_eq!(ui.debug_bounds("divider-Sidebar").unwrap(), sidebar);
    assert_eq!(state(), unpinned);
}

#[test]
fn copies_have_independent_range_menus_and_plot_settings() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "range");
    click(&mut ui, "range-option-2");
    let range = ui.debug_bounds("range").unwrap();
    click(&mut ui, "actions-magnitude");
    click(&mut ui, "Duplicate below");
    ui.simulate_click(range.center(), Default::default());
    click(&mut ui, "range-option-0");
    let ranges = cx.read(|cx| {
        window
            .read(cx)
            .unwrap()
            .workspace
            .layout()
            .geometry(viewport(1100., 700.))
            .panes
            .into_iter()
            .filter(|(t, _)| t.pane == Pane::Magnitude)
            .map(|(t, _)| t.settings.range)
            .collect::<Vec<_>>()
    });
    assert_eq!(ranges, [12., 24.]);
}

#[test]
fn compass_drop_splits_only_the_hovered_tile_and_undo_restores_the_layout() {
    let (cx, window, mut ui) = setup();
    let original = ui.debug_bounds("pane-magnitude").unwrap();
    let grip = ui.debug_bounds("grip-impulse").unwrap().center();
    ui.simulate_mouse_down(grip, MouseButton::Left, Default::default());
    ui.simulate_mouse_move(original.center(), MouseButton::Left, Default::default());
    let right = ui.debug_bounds("dock-Compass(Right)").unwrap().center();
    ui.simulate_mouse_move(right, MouseButton::Left, Default::default());
    ui.simulate_mouse_up(right, MouseButton::Left, Default::default());
    let mag = ui.debug_bounds("pane-magnitude").unwrap();
    let impulse = ui.debug_bounds("pane-impulse").unwrap();
    assert_eq!(mag.left(), original.left());
    assert_eq!(impulse.right(), original.right());
    assert_eq!(impulse.top(), original.top());
    assert_eq!(impulse.bottom(), original.bottom());
    assert!(mag.right() < impulse.left());
    // Changing a setting after moving a tile must not undo the move with it.
    click(&mut ui, "range");
    click(&mut ui, "range-option-2");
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
                .range
        })
    };
    assert_eq!(range(), 24.);
    ui.simulate_keystrokes("ctrl-z");
    assert_eq!(range(), 18.);
    assert_eq!(ui.debug_bounds("pane-magnitude").unwrap(), mag);
    ui.simulate_keystrokes("ctrl-z");
    assert_eq!(ui.debug_bounds("pane-magnitude").unwrap(), original);
    assert!(!cx.read(|cx| window.read(cx).unwrap().workspace.tiling().can_undo()));
}

#[test]
fn tile_picker_navigates_from_the_current_view_and_returns_focus() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "name-magnitude");
    ui.simulate_keystrokes("down escape");
    assert!(ui.debug_bounds("pick-phase").is_none());
    assert!(ui.debug_bounds("pane-magnitude").is_some());
    click(&mut ui, "name-magnitude");
    ui.simulate_keystrokes("down enter");
    assert!(ui.debug_bounds("pane-magnitude").is_none());
    ui.simulate_keystrokes("ctrl-z");
    assert!(ui.debug_bounds("pane-magnitude").is_some());
    assert!(!cx.read(|cx| window.read(cx).unwrap().workspace.tiling().can_undo()));
}

#[test]
fn switching_popup_triggers_dismisses_the_previous_menu() {
    let (_cx, _window, mut ui) = setup();
    click(&mut ui, "name-magnitude");
    click(&mut ui, "actions-phase");
    assert!(ui.debug_bounds("pick-phase").is_none());
    assert!(ui.debug_bounds("Close tile").is_some());
    click(&mut ui, "actions-phase");
    assert!(ui.debug_bounds("Close tile").is_none());
    click(&mut ui, "name-magnitude");
    click(&mut ui, "name-magnitude");
    assert!(ui.debug_bounds("pick-phase").is_none());
}

#[test]
fn plot_undo_skips_no_ops_and_is_scoped_to_the_active_layout() {
    let (cx, window, mut ui) = setup();
    let can_undo = || cx.read(|cx| window.read(cx).unwrap().workspace.tiling().can_undo());
    click(&mut ui, "range");
    click(&mut ui, "range-option-1");
    assert!(!can_undo());
    click(&mut ui, "coherence");
    click(&mut ui, "wrap");
    ui.simulate_keystrokes("end enter");
    click(&mut ui, "layout-3");
    assert!(!can_undo());
    click(&mut ui, "banding");
    ui.simulate_keystrokes("home enter");
    assert!(can_undo());
    ui.simulate_keystrokes("cmd-z");
    assert!(!can_undo());
    click(&mut ui, "layout-0");
    ui.simulate_keystrokes("ctrl-z");
    assert!(can_undo());
    ui.dispatch_action(crate::chrome::UndoLayout);
    assert!(!can_undo());
}

#[test]
fn workspace_bindings_respect_editors_menus_and_key_repeat() {
    let (cx, window, mut ui) = setup();
    click(&mut ui, "coherence");
    click(&mut ui, "name-magnitude");
    ui.simulate_keystrokes("ctrl-z c escape");
    click(&mut ui, "project-menu");
    ui.simulate_keystrokes("ctrl-z c escape");
    click(&mut ui, "delay");
    ui.simulate_keystrokes("ctrl-z c space escape");
    ui.simulate_event(gpui::KeyDownEvent {
        keystroke: gpui::Keystroke::parse("space").unwrap(),
        is_held: true,
        prefer_character_input: false,
    });
    cx.read(|cx| {
        let app = window.read(cx).unwrap();
        assert!(app.workspace.tiling().can_undo());
        assert_eq!(app.comparison.saved_ids().len(), 0);
        assert!(!app.transport.paused);
    });
}

#[test]
fn dragging_history_stops_at_phase_minimum_and_keeps_response_fixed() {
    let (_, _, mut ui) = setup();
    let response = ui.debug_bounds("divider-Response").unwrap();
    let history = ui.debug_bounds("divider-History").unwrap();
    let start = history.center();
    ui.simulate_mouse_down(start, MouseButton::Left, Default::default());
    for delta in [-30., -200., 55.] {
        ui.simulate_mouse_move(
            start + point(px(0.), px(delta)),
            MouseButton::Left,
            Default::default(),
        );
        assert_eq!(ui.debug_bounds("divider-Response").unwrap(), response);
        if delta == -200. {
            assert_eq!(ui.debug_bounds("pane-phase").unwrap().size.height, px(124.));
        } else {
            assert_eq!(
                ui.debug_bounds("divider-History").unwrap().center().y,
                start.y + px(delta)
            );
        }
    }
    ui.simulate_mouse_up(
        start + point(px(0.), px(55.)),
        MouseButton::Left,
        Default::default(),
    );
    ui.simulate_keystrokes("ctrl-z");
    assert_eq!(ui.debug_bounds("divider-History").unwrap(), history);
    assert_eq!(ui.debug_bounds("divider-Response").unwrap(), response);
}

#[test]
fn an_open_phase_menu_survives_a_move_to_a_compact_header() {
    for choose in [false, true] {
        let (cx, window, mut ui) = setup();
        cx.simulate_window_resize(window.into(), size(px(1600.), px(900.)));
        cx.run_until_parked();
        for _ in 0..2 {
            click(&mut ui, "actions-phase");
            click(&mut ui, "Duplicate to right");
        }
        click(&mut ui, "wrap");

        ui.simulate_scale_factor_change(1.25);
        cx.simulate_window_resize(window.into(), size(px(1100.), px(700.)));
        cx.run_until_parked();

        assert!(ui.debug_bounds("pane-phase").unwrap().size.width <= px(180.));
        if choose {
            click(&mut ui, "wrap-option-1");
        } else {
            ui.simulate_keystrokes("escape");
        }
        assert!(ui.debug_bounds("wrap-options").is_none());
        let changed = cx.read(|cx| {
            window
                .read(cx)
                .unwrap()
                .workspace
                .layout()
                .geometry(viewport(1100., 700.))
                .panes
                .iter()
                .any(|(tile, _)| tile.pane == Pane::Phase && tile.settings.wrap == 360.)
        });
        assert_eq!(changed, choose);

        ui.simulate_keystrokes("space");
        assert!(cx.read(|cx| window.read(cx).unwrap().transport.paused));
    }
}

#[test]
fn docking_targets_follow_the_new_display_before_the_next_pointer_event() {
    let (cx, window, mut ui) = setup();
    let grip = ui.debug_bounds("grip-phase").unwrap().center();
    ui.simulate_mouse_down(grip, MouseButton::Left, Default::default());
    ui.simulate_mouse_move(
        grip + point(px(7.), px(0.)),
        MouseButton::Left,
        Default::default(),
    );

    ui.simulate_scale_factor_change(1.25);
    let size = audio_toolkit_shell::default_window_size();
    cx.simulate_window_resize(window.into(), size);
    cx.run_until_parked();

    let right = size.width - px(audio_toolkit_tiling::GUTTER);
    let dest = ui.debug_bounds("dock-Outer(Right)").unwrap().center();
    assert!((dest.x - (right - px(9.))).abs() <= px(1.), "{dest:?}");
    ui.simulate_mouse_up(dest, MouseButton::Left, Default::default());
    assert!((ui.debug_bounds("pane-phase").unwrap().right() - right).abs() <= px(1.));
}
