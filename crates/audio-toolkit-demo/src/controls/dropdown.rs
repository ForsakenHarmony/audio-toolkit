use crate::{layout::TileId, AudioToolkitApp};
use audio_toolkit_ui::OpenDropdown;

impl audio_toolkit_tiling::DropdownHost for AudioToolkitApp {
    fn open_dropdown(&self) -> Option<&(TileId, OpenDropdown)> {
        self.dropdown.as_ref()
    }
    fn set_dropdown(&mut self, menu: Option<(TileId, OpenDropdown)>) {
        self.dropdown = menu;
    }
}
