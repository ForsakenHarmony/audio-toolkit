//! Presets share responsive branches until the user moves a divider.
use super::{Layout, Pane, Rect, TileId, Viewport};
use crate::metrics::{COMPACT_HEIGHT, FOLDED_HISTORY_HEIGHT};
use audio_toolkit_tiling::Axis::{X, Y};
use Pane::*;

type Preset = audio_toolkit_tiling::Preset<Pane>;

fn leaf(pane: Pane) -> Preset {
    Preset::leaf(TileId(pane as usize), pane)
}

fn sidebar(main: Preset) -> Preset {
    let sidebar = Preset::split(
        "Project",
        Y,
        [170., 135.],
        |viewport, bounds| {
            (bounds.h
                - if viewport.height <= COMPACT_HEIGHT {
                    299.
                } else {
                    314.
                })
            .min(390.)
        },
        [leaf(Project), leaf(Inspector)],
    );
    Preset::split(
        "Sidebar",
        X,
        [196., 610.],
        |viewport, _| (viewport.width * 0.18).clamp(224., 290.),
        [sidebar, main],
    )
}

fn response() -> Preset {
    Preset::split(
        "Response",
        Y,
        [140., 124.],
        |_, bounds| bounds.h * 0.55,
        [leaf(Magnitude), leaf(Phase)],
    )
}

fn stack(
    top: Preset,
    bottom: Pane,
    threshold: Option<f32>,
    size: fn(Viewport, Rect) -> f32,
) -> Preset {
    Preset::split("History", Y, [268., 90.], size, [top, leaf(bottom)])
        .foldable(History, 45., threshold)
}

fn controls(center: Preset, lower: Pane) -> Preset {
    let bottom = Preset::split(
        "Transfer",
        Y,
        [128., 105.],
        |viewport, _| {
            if viewport.height <= COMPACT_HEIGHT {
                275.
            } else {
                293.
            }
        },
        [leaf(Transfer), leaf(lower)],
    );
    let controls = Preset::split(
        "Live",
        Y,
        [111., 332.],
        |viewport, _| {
            if viewport.height <= COMPACT_HEIGHT {
                111.
            } else {
                117.
            }
        },
        [leaf(Live), bottom],
    );
    Preset::split(
        "Controls",
        X,
        [350., 204.],
        audio_toolkit_shell::controls_divider,
        [center, controls],
    )
    .compact_minimum(audio_toolkit_shell::COMPACT_CONTROLS)
}

pub(crate) fn compare() -> Layout {
    let center = stack(
        response(),
        History,
        Some(FOLDED_HISTORY_HEIGHT),
        |_, bounds| bounds.h * 0.68,
    );
    Layout::new(
        sidebar(controls(center, Impulse)),
        TileId(Magnitude as usize),
    )
}

pub(crate) fn transfer() -> Layout {
    Layout::new(controls(response(), Impulse), TileId(Magnitude as usize))
}

pub(crate) fn impulse() -> Layout {
    let center = stack(leaf(Impulse), Magnitude, None, |_, bounds| bounds.h * 0.60);
    Layout::new(sidebar(center), TileId(Impulse as usize))
}

pub(crate) fn spectrum() -> Layout {
    let center = stack(leaf(Rta), History, None, |_, bounds| bounds.h * 0.47);
    Layout::new(controls(center, Project), TileId(Rta as usize))
}
