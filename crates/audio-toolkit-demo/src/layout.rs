//! Audio-specific panes, per-tile display settings and workspace presets.
use audio_toolkit_shell::{FOOTER_HEIGHT, TITLE_BAR_HEIGHT};
use audio_toolkit_tiling::Viewport;
pub(crate) use audio_toolkit_tiling::{Rect, TileId};
pub(crate) type Tile = audio_toolkit_tiling::Tile<Pane>;
pub(crate) type Layout = audio_toolkit_tiling::Layout<Pane>;

pub(crate) fn viewport(width: f32, height: f32) -> Viewport {
    Viewport {
        width,
        height,
        top: TITLE_BAR_HEIGHT,
        bottom: FOOTER_HEIGHT,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pane {
    Project,
    Inspector,
    Magnitude,
    Phase,
    History,
    Rta,
    Live,
    Transfer,
    Impulse,
}

impl audio_toolkit_tiling::Pane for Pane {
    type Settings = PlotSettings;
    const ALL: &'static [Self] = &[
        Self::Project,
        Self::Inspector,
        Self::Magnitude,
        Self::Phase,
        Self::History,
        Self::Rta,
        Self::Live,
        Self::Transfer,
        Self::Impulse,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Project => "Project",
            Self::Inspector => "Inspector",
            Self::Magnitude => "Magnitude",
            Self::Phase => "Phase",
            Self::History => "Spectrograph",
            Self::Rta => "RTA",
            Self::Live => "Live",
            Self::Transfer => "Transfer",
            Self::Impulse => "Impulse",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Project => "project",
            Self::Inspector => "inspector",
            Self::Magnitude => "magnitude",
            Self::Phase => "phase",
            Self::History => "history",
            Self::Rta => "rta",
            Self::Live => "transport",
            Self::Transfer => "transfer",
            Self::Impulse => "impulse",
        }
    }

    fn extend_under_header(self) -> bool {
        matches!(
            self,
            Self::Magnitude | Self::Phase | Self::Rta | Self::Impulse | Self::History
        )
    }

    fn title_min_width(self, width: f32) -> f32 {
        if width >= 475. && matches!(self, Self::Magnitude | Self::Phase) {
            83.4
        } else {
            0.
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PlotSettings {
    pub range: f32,
    pub wrap: f32,
    pub banding: u8,
    pub impulse_duration: Option<u8>,
    pub coherence: Option<bool>,
}

impl Default for PlotSettings {
    fn default() -> Self {
        Self {
            range: 18.,
            wrap: 180.,
            banding: 12,
            impulse_duration: None,
            coherence: None,
        }
    }
}

pub(crate) mod presets;
#[cfg(test)]
mod tests;
