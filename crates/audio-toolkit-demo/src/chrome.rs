mod footer;
mod menus;
mod titlebar;

pub(crate) use footer::footer;
pub(crate) use titlebar::TitleBar;

pub(crate) const CAPTURE_LIVE: &str = "Capture live";

gpui::actions!(
    chrome,
    [
        CaptureLive,
        TogglePause,
        UndoLayout,
        SoloSelected,
        ShowAll,
        LiveOnly,
        ReturnToLatest,
        ToggleMaximize,
        ResetLayout,
        RenameProject,
        RemoveLayout
    ]
);

#[cfg(all(test, debug_assertions))]
mod tests;
