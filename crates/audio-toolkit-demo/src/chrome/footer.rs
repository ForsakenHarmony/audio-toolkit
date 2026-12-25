use audio_toolkit_shell::{self as shell, shortcut};
use gpui::{div, prelude::*, px, IntoElement, Pixels};

pub(crate) fn footer(
    active: &'static str,
    maximized: bool,
    pinned: bool,
    width: Pixels,
    status: &'static str,
    show_shortcuts: bool,
) -> impl IntoElement {
    let shortcuts = show_shortcuts && !maximized;
    let cursor_hint = match (pinned, shortcuts && width < px(1100.)) {
        (true, true) => "Click plot to unpin",
        (false, true) => "Hover to inspect",
        (true, false) => "Cursor pinned · Click a plot to release",
        (false, false) => "Move across plots to inspect",
    };
    shell::footer()
        .child(shell::footer_label(active))
        .when(show_shortcuts && maximized, |row| {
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
                .into_iter()
                .take(if width < px(810.) { 4 } else { 6 })
                .map(|(key, label)| shortcut(key, label)),
            )
        })
        .child(div().flex_1().min_w_0().truncate().child(cursor_hint))
        .child("Simulated audio")
        .child(shell::footer_divider())
        .child(shell::status(status))
}
