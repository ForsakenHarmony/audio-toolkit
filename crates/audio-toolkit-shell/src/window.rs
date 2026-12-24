//! Native window and application menu setup.
use crate::{workspace_bar::OpenSettings, TITLE_BAR_HEIGHT};
use gpui::{prelude::*, *};

actions!(audio_toolkit, [CloseWindow, Quit]);

struct WorkspaceKeys;
impl Global for WorkspaceKeys {}

fn bind_workspace_keys(cx: &mut App) {
    if cx.has_global::<WorkspaceKeys>() {
        return;
    }
    cx.set_global(WorkspaceKeys);
    let workspace = Some("Workspace && !TitleMenu");
    let settings = if cfg!(target_os = "macos") {
        "cmd-,"
    } else {
        "ctrl-,"
    };
    cx.bind_keys([
        KeyBinding::new(settings, OpenSettings, None),
        KeyBinding::new("cmd-z", crate::Undo, workspace),
        KeyBinding::new("cmd-shift-z", crate::Redo, workspace),
        KeyBinding::new("ctrl-z", crate::Undo, workspace),
        KeyBinding::new("ctrl-y", crate::Redo, workspace),
        KeyBinding::new("ctrl-shift-z", crate::Redo, workspace),
    ]);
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
    bind_workspace_keys(cx);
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

pub fn open_workspace<V: Render + 'static>(
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut Context<V>) -> V + 'static,
) {
    bind_workspace_keys(cx);
    open_main_window(cx, build);
}

pub fn open_main_window<V: Render + 'static>(
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut Context<V>) -> V + 'static,
) {
    crate::scale::InterfaceScale::load(cx);
    // AppKit registers the window in the Window menu when GPUI first sets its title.
    init_app(cx);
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
        cx.update(|cx| cx.activate(true));
    })
    .detach();
}

fn init_app(cx: &mut App) {
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.bind_keys([
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-w", CloseWindow, None),
    ]);
    #[cfg(target_os = "macos")]
    crate::macos::install(cx, cx.has_global::<WorkspaceKeys>());
    #[cfg(not(target_os = "macos"))]
    cx.set_menus([
        Menu::new("Audio Toolkit").items([MenuItem::action("Quit Audio Toolkit", Quit)]),
        Menu::new("File").items([MenuItem::action("Close Window", CloseWindow)]),
    ]);
}
