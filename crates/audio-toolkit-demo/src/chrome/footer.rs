use audio_toolkit_shell::{self as shell, shortcut};
use audio_toolkit_theme::THEME;
use gpui::{div, prelude::*, px, rgb, Context, IntoElement, Pixels};

use super::menus::show_hints;
use crate::AudioToolkitApp;

pub(crate) fn footer(
    active: &'static str,
    can_undo: bool,
    maximized: bool,
    pinned: bool,
    width: Pixels,
    status: &'static str,
    cx: &mut Context<AudioToolkitApp>,
) -> impl IntoElement {
    let shortcuts = show_hints(cx) && !maximized;
    let cursor_hint = match (pinned, shortcuts && width < px(1100.)) {
        (true, true) => "Click plot to unpin",
        (false, true) => "Hover to inspect",
        (true, false) => "Cursor pinned · Click a plot to release",
        (false, false) => "Move across plots to inspect",
    };
    shell::footer(active)
        .when(show_hints(cx) && maximized, |row| {
            row.child(shortcut("Esc", "Restore tile"))
        })
        .when(shortcuts, |row| {
            row.children(
                [
                    ("Drag", "Dock tile"),
                    ("Alt-drag", "Copy tile"),
                    ("Space", "Pause / resume"),
                    ("C", super::CAPTURE_LIVE),
                    ("Click", "Pin cursor"),
                    ("Shift-click", "Set B"),
                ]
                .map(|(key, label)| shortcut(key, label)),
            )
        })
        .child(div().flex_1().min_w_0().truncate().child(cursor_hint))
        .children(shell::layout_buttons(can_undo))
        .child("Simulated audio")
        .child(div().w(px(1.)).h(px(13.)).bg(rgb(THEME.colors.border)))
        .child(shell::status(status))
}
