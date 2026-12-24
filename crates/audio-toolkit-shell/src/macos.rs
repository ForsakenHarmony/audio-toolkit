//! Native menu commands shared by Measurement and the comparison demo.
use crate::{
    window::{CloseWindow, Quit},
    workspace_bar::OpenSettings,
    ResetLayout,
};
use audio_toolkit_ui::edit;
use gpui::{prelude::*, App, Div, KeyBinding, Menu, MenuItem, OsAction, SystemMenuType};
use objc2_app_kit::NSApplication;
use objc2_foundation::{MainThreadMarker, NSString};

gpui::actions!(
    audio_toolkit,
    [
        About,
        Hide,
        HideOthers,
        ShowAll,
        Minimize,
        Zoom,
        FullScreen,
        BringAllToFront,
        Help,
        AudioGuide,
        ReportIssue
    ]
);

pub(super) fn bind_window(root: Div) -> Div {
    root.on_action(|_: &Minimize, window, _| window.minimize_window())
        .on_action(|_: &Zoom, window, _| window.zoom_window())
        .on_action(|_: &FullScreen, window, _| window.toggle_fullscreen())
}

pub(super) fn install(cx: &mut App, workspace: bool) {
    let mtm = MainThreadMarker::new().expect("GPUI runs on the main thread");
    let app = NSApplication::sharedApplication(mtm);
    cx.on_action(move |_: &About, _| {
        NSApplication::sharedApplication(mtm).orderFrontStandardAboutPanel(None)
    });
    cx.on_action(move |_: &BringAllToFront, _| {
        NSApplication::sharedApplication(mtm).arrangeInFront(None)
    });
    cx.on_action(|_: &Hide, cx| cx.hide());
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
    cx.on_action(|_: &Help, cx| {
        cx.open_url(
            "https://github.com/ForsakenHarmony/audio-toolkit/blob/main/docs/workspace-port.md",
        )
    });
    cx.on_action(|_: &AudioGuide, cx| {
        cx.open_url(
            "https://github.com/ForsakenHarmony/audio-toolkit/blob/main/docs/audio-devices.md",
        )
    });
    cx.on_action(|_: &ReportIssue, cx| {
        cx.open_url("https://github.com/ForsakenHarmony/audio-toolkit/issues/new")
    });
    edit::init(cx);
    cx.bind_keys([
        KeyBinding::new("cmd-h", Hide, None),
        KeyBinding::new("cmd-alt-h", HideOthers, None),
        KeyBinding::new("cmd-m", Minimize, None),
        KeyBinding::new("ctrl-cmd-f", FullScreen, None),
        KeyBinding::new("cmd-shift-/", Help, None),
    ]);
    cx.set_menus(menus(workspace));
    if let Some(help) = app
        .mainMenu()
        .and_then(|menu| menu.itemWithTitle(&NSString::from_str("Help")))
        .and_then(|item| item.submenu())
    {
        app.setHelpMenu(Some(&help));
    }
}

fn menus(workspace: bool) -> Vec<Menu> {
    let mut application = vec![
        MenuItem::action("About Audio Toolkit", About),
        MenuItem::separator(),
    ];
    let mut view = Vec::new();
    if workspace {
        application.extend([
            MenuItem::action("Settings…", OpenSettings),
            MenuItem::separator(),
        ]);
        view.extend([
            MenuItem::action("Reset Layout", ResetLayout),
            MenuItem::separator(),
        ]);
    }
    application.extend([
        MenuItem::os_submenu("Services", SystemMenuType::Services),
        MenuItem::separator(),
        MenuItem::action("Hide Audio Toolkit", Hide),
        MenuItem::action("Hide Others", HideOthers),
        MenuItem::action("Show All", ShowAll),
        MenuItem::separator(),
        MenuItem::action("Quit Audio Toolkit", Quit),
    ]);
    view.push(MenuItem::action("Toggle Full Screen", FullScreen));
    vec![
        Menu::new("Audio Toolkit").items(application),
        Menu::new("File").items([MenuItem::action("Close Window", CloseWindow)]),
        Menu::new("Edit").items([
            MenuItem::os_action("Undo", edit::Undo, OsAction::Undo),
            MenuItem::os_action("Redo", edit::Redo, OsAction::Redo),
            MenuItem::separator(),
            MenuItem::os_action("Cut", edit::Cut, OsAction::Cut),
            MenuItem::os_action("Copy", edit::Copy, OsAction::Copy),
            MenuItem::os_action("Paste", edit::Paste, OsAction::Paste),
            MenuItem::action("Delete", edit::DeleteSelection),
            MenuItem::os_action("Select All", edit::SelectAll, OsAction::SelectAll),
        ]),
        Menu::new("View").items(view),
        Menu::new("Window").items([
            MenuItem::action("Minimize", Minimize),
            MenuItem::action("Zoom", Zoom),
            MenuItem::separator(),
            MenuItem::action("Bring All to Front", BringAllToFront),
        ]),
        Menu::new("Help").items([
            MenuItem::action("Audio Toolkit Help", Help),
            MenuItem::action("Audio Device Guide", AudioGuide),
            MenuItem::separator(),
            MenuItem::action("Report an Issue…", ReportIssue),
        ]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_menu_routes_workspace_commands_through_the_standard_menus() {
        let bar = menus(true);
        assert_eq!(
            bar.iter()
                .map(|menu| menu.name.as_ref())
                .collect::<Vec<&str>>(),
            ["Audio Toolkit", "File", "Edit", "View", "Window", "Help"]
        );
        let contains = |menu: &str, label: &str, command: &dyn gpui::Action| {
            bar.iter().find(|m| m.name == menu).unwrap().items.iter().any(|item| {
                matches!(item, MenuItem::Action {name, action, ..} if name == label && action.partial_eq(command))
            })
        };
        assert!(contains("Audio Toolkit", "Settings…", &OpenSettings));
        assert!(contains("Edit", "Undo", &edit::Undo));
        assert!(contains("Edit", "Redo", &edit::Redo));
        assert!(contains("View", "Reset Layout", &ResetLayout));
    }
}
