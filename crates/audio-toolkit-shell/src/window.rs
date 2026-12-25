//! Native window and application menu setup.
use crate::{workspace_bar::OpenSettings, TITLE_BAR_HEIGHT};
use gpui::{prelude::*, *};
use std::rc::Rc;

actions!(audio_toolkit, [CloseWindow, Quit]);

/// Use the same per-window decision for native close and Close Window.
pub struct CloseHandler(Rc<CloseDecision>);

type CloseDecision = dyn Fn(&mut Window, &mut App) -> bool;

impl CloseHandler {
    pub fn new<V: 'static>(
        window: &Window,
        cx: &Context<V>,
        decide: fn(&mut V, &mut Window, &mut Context<V>) -> bool,
    ) -> Self {
        let view = cx.weak_entity();
        let decision: Rc<CloseDecision> = Rc::new(move |window, cx| {
            view.update(cx, |view, cx| decide(view, window, cx))
                .unwrap_or(true)
        });
        let native = decision.clone();
        window.on_window_should_close(cx, move |window, cx| native(window, cx));
        Self(decision)
    }

    pub fn root(&self, container: Div) -> Div {
        let decide = self.0.clone();
        crate::styled_root(container).on_action(move |_: &CloseWindow, window, cx| {
            if decide(window, cx) {
                window.remove_window();
            }
        })
    }
}

struct WindowActions;
impl Global for WindowActions {}

fn bind_window_actions(cx: &mut App) {
    if cx.has_global::<WindowActions>() {
        return;
    }
    cx.set_global(WindowActions);
    let close = if cfg!(target_os = "macos") {
        "cmd-w"
    } else {
        "ctrl-w"
    };
    cx.bind_keys([
        KeyBinding::new(close, CloseWindow, None),
        KeyBinding::new("cmd-q", Quit, None),
    ]);
    // All desktop entry points quit on last close. Let each window finish
    // pending work before it agrees to close, including the active window.
    cx.on_action(|_: &Quit, cx| {
        cx.defer(|cx| {
            for handle in cx.windows() {
                let _ = handle.update(cx, |_, window, cx| {
                    window.dispatch_action(Box::new(CloseWindow), cx);
                });
            }
        });
    });
}

struct WorkspaceKeys;
impl Global for WorkspaceKeys {}

fn bind_workspace_keys(cx: &mut App) {
    if cx.has_global::<WorkspaceKeys>() {
        return;
    }
    bind_window_actions(cx);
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
    init_workspace(cx, Vec::new());
    open_window(cx, build);
}

pub fn init_workspace(cx: &mut App, file_items: Vec<MenuItem>) {
    bind_workspace_keys(cx);
    init_app(cx, file_items);
}

pub fn open_main_window<V: Render + 'static>(
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut Context<V>) -> V + 'static,
) {
    init_app(cx, Vec::new());
    open_window(cx, build);
}

/// Open another window without reinstalling menus or reloading preferences.
pub fn open_window<V: Render + 'static>(
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut Context<V>) -> V + 'static,
) {
    // GPUI cascades from the active window. macOS can report no main window
    // even with projects open, so offset the centered fallback as well.
    let window_bounds = cx.active_window().is_none().then(|| {
        let mut bounds = Bounds::centered(None, default_window_size(), cx);
        if let Some(display) = cx.primary_display() {
            let margin = bounds.origin - display.visible_bounds().origin;
            let offset = px(25. * cx.windows().len() as f32);
            bounds.origin += point(offset, offset).min(&margin);
        }
        WindowBounds::Windowed(bounds)
    });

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
            window_bounds,
            window_min_size: Some(minimum_window_size()),
            ..Default::default()
        },
        move |window, cx| cx.new(|entity_cx| build(window, entity_cx)),
    );
    cx.spawn(async move |cx| match opening.await {
        Ok(_) => cx.update(|cx| cx.activate(true)),
        Err(error) => cx.update(|cx| {
            eprintln!("Could not open window: {error}");
            if cx.windows().is_empty() {
                cx.quit();
            }
        }),
    })
    .detach();
}

fn init_app(cx: &mut App, mut file_items: Vec<MenuItem>) {
    // AppKit registers windows when GPUI first sets their titles.
    crate::scale::InterfaceScale::load(cx);
    file_items.push(MenuItem::action("Close Window", CloseWindow));
    let file = Menu::new("File").items(file_items);
    bind_window_actions(cx);
    #[cfg(target_os = "macos")]
    crate::macos::install(cx, cx.has_global::<WorkspaceKeys>(), file);
    #[cfg(not(target_os = "macos"))]
    cx.set_menus([
        Menu::new("Audio Toolkit").items([MenuItem::action("Quit Audio Toolkit", Quit)]),
        file,
    ]);
}

#[cfg(test)]
mod tests {
    use super::{workspace_focus, CloseHandler, CloseWindow, Quit};
    use gpui::{div, prelude::*, Context, FocusHandle, TestAppContext, VisualTestContext, Window};

    struct Document {
        focus: FocusHandle,
        close: CloseHandler,
        allow: bool,
    }

    impl Render for Document {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.close.root(div()).track_focus(&self.focus)
        }
    }

    #[test]
    fn native_close_close_window_and_quit_respect_each_window_decision() {
        let mut cx = TestAppContext::single();
        let mut open = |allow| {
            cx.add_window(|window, cx| Document {
                focus: workspace_focus(window, cx),
                close: CloseHandler::new(window, cx, |view: &mut Document, _, _| view.allow),
                allow,
            })
        };
        let protected = open(false);
        let other = open(true);
        let mut ui = VisualTestContext::from_window(protected.into(), &cx);
        cx.run_until_parked();

        assert!(!ui.simulate_close());
        cx.dispatch_action(protected.into(), CloseWindow);
        assert!(cx.read(|cx| protected.read(cx).is_ok()));

        cx.dispatch_action(other.into(), Quit);
        cx.run_until_parked();
        assert_eq!(cx.windows(), vec![protected.into()]);

        protected
            .update(&mut cx, |view, _, _| view.allow = true)
            .unwrap();
        assert!(ui.simulate_close());
        cx.dispatch_action(protected.into(), CloseWindow);
        assert!(cx.windows().is_empty());
    }
}
