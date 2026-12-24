use crate::{Host, TileId};
use audio_toolkit_ui::{Dropdown, OpenDropdown};
use gpui::{Context, Div, IntoElement};

/// One open dropdown per workspace, scoped to the tile that owns its trigger.
pub trait DropdownHost: Host {
    fn open_dropdown(&self) -> Option<&(TileId, OpenDropdown)>;
    fn set_dropdown(&mut self, menu: Option<(TileId, OpenDropdown)>);

    /// A compact header still needs its active trigger for focus and dismissal.
    fn has_open_dropdown(&self, tile: TileId) -> bool {
        self.open_dropdown().is_some_and(|(id, _)| *id == tile)
    }

    /// Keep focus on the trigger while moving through the options. Commit only
    /// on a click, Enter or Space, so Escape always restores the prior value.
    fn dropdown(
        &self,
        tile: TileId,
        dropdown: Dropdown,
        trigger: Div,
        cx: &mut Context<Self>,
        choose: impl Fn(&mut Self, usize, &mut Context<Self>) + Copy + 'static,
    ) -> impl IntoElement {
        dropdown.render(
            trigger,
            self.open_dropdown()
                .filter(|(id, _)| *id == tile)
                .map(|(_, menu)| menu),
            cx,
            move |this, menu| {
                if menu.is_some() {
                    this.tiling_mut().focus(tile);
                }
                this.set_dropdown(menu.map(|menu| (tile, menu)));
            },
            choose,
        )
    }
}
