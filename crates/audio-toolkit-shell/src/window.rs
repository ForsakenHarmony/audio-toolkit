//! Native window and application menu setup.
use crate::TITLE_BAR_HEIGHT;
use gpui::{prelude::*, *};
use std::{cell::Cell, rc::Rc};

actions!(
    audio_toolkit,
    [CloseWindow, Quit, Hide, HideOthers, ShowAll]
);

pub fn workspace_menus() -> Vec<Menu> {
    vec![
        #[cfg(target_os = "macos")]
        Menu::new("Layout").items([
            MenuItem::action("Undo Layout Change", crate::UndoLayout),
            MenuItem::action("Reset Layout", crate::ResetLayout),
        ]),
    ]
}

pub fn default_window_size() -> Size<Pixels> {
    size(px(1440.), px(900.))
}

pub fn minimum_window_size() -> Size<Pixels> {
    size(px(1000.), px(610.))
}

/// Keep keyboard navigation working when a focused control disappears, such
/// as Stop after a sweep or a dropdown in a header that became compact.
pub fn workspace_focus<T: 'static>(window: &mut Window, cx: &mut Context<T>) -> FocusHandle {
    let focus = cx.focus_handle();
    focus.focus(window, cx);
    cx.on_focus_lost(window, |_, window, cx| {
        if let Some(target) = window.focus_lost_restore_target(cx) {
            target.focus(window, cx);
            // Rebuild focus-dependent shortcuts after GPUI finishes changing focus.
            cx.defer_in(window, |_, _, cx| cx.notify());
        }
    })
    .detach();
    focus
}

/// GPUI also reports moves and display scale changes through the bounds observer.
/// Keep interactions active while the platform adjusts the viewport for a new scale.
pub fn observe_window_resize<T: 'static>(
    window: &mut Window,
    cx: &Context<T>,
    mut on_resize: impl FnMut(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Subscription {
    let mut size = window.viewport_size();
    let mut scale = window.scale_factor();
    let changing_scale = Rc::new(Cell::new(false));
    cx.observe_window_bounds(window, move |this, window, cx| {
        let next = window.viewport_size();
        let resized = next != size;
        size = next;

        if window.scale_factor() != scale {
            scale = window.scale_factor();
            // Windows can report the move before recalculating the client area.
            // Treat both notifications as one display change until the next frame.
            changing_scale.set(true);
            let changing_scale = changing_scale.clone();
            window.on_next_frame(move |_, _| changing_scale.set(false));
        }

        if resized && !changing_scale.get() {
            on_resize(this, window, cx);
        }
    })
}

pub fn open_main_window<V: Render + 'static>(
    cx: &mut App,
    extra_menus: Vec<Menu>,
    build: impl FnOnce(&mut Window, &mut Context<V>) -> V + 'static,
) {
    let bounds = Bounds::centered(None, default_window_size(), cx);

    let opening = cx.open_window(
        WindowOptions {
            titlebar: if cfg!(target_os = "macos") {
                // GPUI takes the inset to the AppKit button frame, including its padding.
                const BUTTON_HEIGHT: f32 = 16.;
                let top = (TITLE_BAR_HEIGHT - BUTTON_HEIGHT) / 2.;
                Some(TitlebarOptions {
                    title: None,
                    appears_transparent: true,
                    traffic_light_position: Some(point(px(9.), px(top))),
                })
            } else {
                None
            },
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(minimum_window_size()),
            ..Default::default()
        },
        move |window, cx| cx.new(|entity_cx| build(window, entity_cx)),
    );
    cx.spawn(async move |cx| {
        opening.await.expect("failed to open window");
        cx.update(|cx| init_app(cx, "Audio Toolkit", extra_menus));
    })
    .detach();
}

fn init_app(cx: &mut App, name: impl Into<SharedString>, extra_menus: Vec<Menu>) {
    let name = name.into();

    cx.activate(true);
    cx.on_action(|_: &Quit, cx| cx.quit());
    #[cfg(target_os = "macos")]
    cx.on_action(|_: &Hide, cx| cx.hide());
    #[cfg(target_os = "macos")]
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
    #[cfg(target_os = "macos")]
    cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
    cx.bind_keys([
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-w", CloseWindow, None),
    ]);
    let mut menus = vec![
        Menu {
            name: name.clone(),
            items: vec![
                #[cfg(target_os = "macos")]
                MenuItem::os_submenu("Services", SystemMenuType::Services),
                #[cfg(target_os = "macos")]
                MenuItem::separator(),
                #[cfg(target_os = "macos")]
                MenuItem::action(format!("Hide {}", name), Hide),
                #[cfg(target_os = "macos")]
                MenuItem::action("Hide Others", HideOthers),
                #[cfg(target_os = "macos")]
                MenuItem::action("Show All", ShowAll),
                #[cfg(target_os = "macos")]
                MenuItem::separator(),
                MenuItem::action(format!("Quit {}", name), Quit),
            ],
            disabled: false,
        },
        Menu {
            name: "File".into(),
            items: vec![MenuItem::action("Close Window", CloseWindow)],
            disabled: false,
        },
    ];
    menus.extend(extra_menus);
    cx.set_menus(menus);
}
