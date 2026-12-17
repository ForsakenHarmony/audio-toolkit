//! Native window and application menu setup.
use crate::{metrics, AudioToolkitApp, CloseWindow};
use gpui::{prelude::*, *};

actions!(audio_toolkit, [Quit, Hide, HideOthers, ShowAll]);

pub fn open_main_window(cx: &mut App) {
    let bounds = Bounds::centered(
        None,
        size(px(metrics::WINDOW_WIDTH), px(metrics::WINDOW_HEIGHT)),
        cx,
    );

    let opening = cx.open_window(
        WindowOptions {
            titlebar: if cfg!(target_os = "macos") {
                // GPUI takes the inset to the AppKit button frame, including its padding.
                const BUTTON_HEIGHT: f32 = 16.;
                let top = (metrics::TITLE_BAR_HEIGHT - BUTTON_HEIGHT) / 2.;
                Some(TitlebarOptions {
                    title: None,
                    appears_transparent: true,
                    traffic_light_position: Some(point(px(9.), px(top))),
                })
            } else {
                None
            },
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(
                px(metrics::MIN_WINDOW_WIDTH),
                px(metrics::MIN_WINDOW_HEIGHT),
            )),
            ..Default::default()
        },
        |window, cx| cx.new(|entity_cx| AudioToolkitApp::new(window, entity_cx)),
    );
    cx.spawn(async move |cx| {
        opening.await.expect("failed to open window");
        cx.update(|cx| init_app(cx, "Audio Toolkit"));
    })
    .detach();
}

fn init_app(cx: &mut App, name: impl Into<SharedString>) {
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
    cx.set_menus(vec![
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
    ]);
}
