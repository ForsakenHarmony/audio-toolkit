mod footer;
mod menus;
mod titlebar;
mod window_controls;

pub(crate) use footer::footer;
pub(crate) use titlebar::TitleBar;

gpui::actions!(
    chrome,
    [
        CaptureTrace,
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
