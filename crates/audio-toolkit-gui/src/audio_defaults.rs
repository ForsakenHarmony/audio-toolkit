use audio_toolkit_project::AudioRouting;
use gpui::{App, Global};
use std::{fs, io, path::PathBuf};

#[derive(Default)]
pub(crate) struct AudioDefaults {
    pub routing: Option<AudioRouting>,
    path: Option<PathBuf>,
}

impl Global for AudioDefaults {}

pub fn load(cx: &mut App) {
    if let Some(dir) = dirs::config_dir() {
        cx.set_global(AudioDefaults::read(dir.join("audio-toolkit/routing.json")));
    }
}

impl AudioDefaults {
    fn read(path: PathBuf) -> Self {
        let routing = fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<AudioRouting>(&bytes).ok())
            .filter(|route| route.rate_hz > 0);
        Self {
            routing,
            path: Some(path),
        }
    }

    pub fn remember(&mut self, route: AudioRouting) {
        if let Some(path) = &self.path {
            if let Err(error) = Self::save(path, &route) {
                eprintln!("Could not save audio defaults: {error}");
            }
        }
        self.routing = Some(route);
    }

    fn save(path: &std::path::Path, route: &AudioRouting) -> io::Result<()> {
        let dir = path.parent().expect("preferences directory");
        fs::create_dir_all(dir)?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer(&mut file, route)?;
        file.persist(path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::{Devices, Setup};

    #[test]
    fn preferences_reopen_the_last_setup_and_ignore_unreadable_data() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("audio-toolkit/routing.json");
        let setup = Setup {
            devices: Devices::Fake(1),
            rate_hz: 96_000,
            output: 1,
            ..Setup::default()
        };
        let mut defaults = AudioDefaults::read(path.clone());

        defaults.remember(setup.routing(&[]).unwrap());

        let saved = AudioDefaults::read(path.clone()).routing.unwrap();
        assert!(Setup::matched(&saved, &[]) == Some(setup));
        std::fs::write(&path, "{").unwrap();
        assert!(AudioDefaults::read(path).routing.is_none());
    }
}
