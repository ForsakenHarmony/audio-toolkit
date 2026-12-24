//! Interface zoom is independent of the platform's display scale.
use audio_toolkit_theme::BASE_REM;
use gpui::{px, App, Global, Pixels, Size, Window};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(crate) const PERCENTAGES: [u16; 5] = [90, 100, 110, 125, 150];

#[derive(Default)]
pub(crate) struct InterfaceScale {
    path: Option<PathBuf>,
    percent: Option<u16>,
}

impl Global for InterfaceScale {}

impl InterfaceScale {
    pub(crate) fn load(cx: &mut App) {
        if let Some(dir) = dirs::config_dir() {
            let path = dir.join("audio-toolkit").join("interface-scale");
            cx.set_global(Self::read(path));
        }
    }

    fn read(path: PathBuf) -> Self {
        let percent = fs::read_to_string(&path)
            .ok()
            .and_then(|value| value.trim().parse().ok())
            .filter(|value| PERCENTAGES.contains(value));
        Self {
            path: Some(path),
            percent,
        }
    }

    pub(crate) fn index(cx: &App) -> usize {
        let percent = cx
            .try_global::<Self>()
            .and_then(|s| s.percent)
            .unwrap_or(100);
        PERCENTAGES.iter().position(|&n| n == percent).unwrap()
    }

    pub(crate) fn select(index: usize, cx: &mut App) {
        let settings = cx.default_global::<Self>();
        let percent = PERCENTAGES[index];
        settings.percent = Some(percent);
        if let Some(path) = &settings.path {
            if let Err(error) = Self::save(path, percent) {
                eprintln!("Could not save interface scale: {error}");
            }
        }
        cx.refresh_windows();
    }

    fn save(path: &Path, percent: u16) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, percent.to_string())
    }
}

/// Layout geometry uses design units. GPUI resolves styles to window pixels
/// using the same multiplier, then applies the native display scale at paint.
pub fn workspace_size(window: &mut Window, cx: &App) -> Size<Pixels> {
    let factor = f32::from(PERCENTAGES[InterfaceScale::index(cx)]) / 100.;
    if window.rem_size() != px(BASE_REM * factor) {
        window.set_rem_size(px(BASE_REM * factor));
        #[cfg(target_os = "macos")]
        window.set_traffic_light_position(gpui::point(
            px(9.),
            px((crate::TITLE_BAR_HEIGHT * factor - 16.) / 2.),
        ));
    }
    window.viewport_size() / factor
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_round_trips_and_rejects_unsupported_values() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("audio-toolkit/interface-scale");
        assert_eq!(InterfaceScale::read(path.clone()).percent, None);

        InterfaceScale::save(&path, 125).unwrap();
        assert_eq!(InterfaceScale::read(path.clone()).percent, Some(125));
        fs::write(&path, "0").unwrap();
        assert_eq!(InterfaceScale::read(path.clone()).percent, None);
    }
}
