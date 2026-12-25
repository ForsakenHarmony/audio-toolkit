//! Split layouts and GPUI tile interactions for caller-defined panes.
//!
//! Build a [Preset] tree for each initial [Layout], keep a [Tiling] per tab,
//! and implement [Host] on the entity that renders the pane contents.
mod divider;
mod dock_overlay;
mod dropdown;
mod frame;
pub mod header;
mod history;
mod layout;
mod menu;
mod tile_menu;
mod tiling;

pub use dropdown::DropdownHost;
pub use history::{EditHistory, HistoryState};
pub use layout::{
    docking, Axis, Divider, Geometry, Layout, Preset, Rect, SplitId, Tile, TileId, Viewport,
};
pub use menu::OpenMenu;
pub use tile_menu::MenuTrigger;
pub use tiling::Tiling;

use audio_toolkit_theme::ui;
use audio_toolkit_ui::MenuSpec;
use gpui::{div, prelude::*, Context, Div, FocusHandle, Stateful, Window};

pub const GUTTER: f32 = 3.;
pub const TILE_HEADER_HEIGHT: f32 = 22.;

/// A view offered by the tile picker. Settings are local to a tile and copied
/// on duplication. Changing the view restores its default settings.
pub trait Pane: Copy + Eq + 'static {
    type Settings: Default + Copy + PartialEq;
    const ALL: &'static [Self];
    fn name(self) -> &'static str;
    fn key(self) -> &'static str;
    /// Most controls start below the header. Plots can use the entire frame.
    fn extend_under_header(self) -> bool {
        false
    }
    fn title_min_width(self, _width: f32) -> f32 {
        0.
    }
}

/// Integration with the owning GPUI entity and its shared popup/focus handling.
pub trait Host: Sized + 'static {
    type Pane: Pane;

    fn tiling(&self) -> &Tiling<Self::Pane>;
    fn tiling_mut(&mut self) -> &mut Tiling<Self::Pane>;
    fn focus_handle(&self) -> &FocusHandle;
    fn menu(&self) -> Option<&OpenMenu>;
    fn dismiss_menu(&mut self);
    /// Run the chosen action and notify the host when the popup closes
    /// so the new selection and trigger state are painted together.
    fn show_menu<A: Copy + 'static>(
        &mut self,
        trigger: MenuTrigger,
        spec: MenuSpec<A>,
        run: impl Fn(&mut Self, A, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    );

    fn body(
        &self,
        frame: Stateful<Div>,
        tile: Tile<Self::Pane>,
        rect: Rect,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div>;
    fn header_controls(
        &self,
        head: Div,
        tile: Tile<Self::Pane>,
        rect: Rect,
        cx: &mut Context<Self>,
    ) -> Div;
}

/// Render between the host's top and bottom bars in a full-window flex
/// column. The surface spans the window width starting at x = 0. The host can
/// observe pane bounds by supplying a container with a prepaint callback.
pub fn surface<H: Host>(
    host: &mut H,
    viewport: Viewport,
    container: impl FnOnce(&H, &[(Tile<H::Pane>, Rect)]) -> Div,
    window: &Window,
    cx: &mut Context<H>,
) -> Div {
    use divider::Dividers;
    use tile_menu::TileMenu;
    let tiling = host.tiling_mut();
    tiling.refresh_dock_targets(viewport);
    let geometry = tiling.layout.geometry(viewport);
    let moving = tiling
        .resize
        .and_then(|drag| geometry.dividers.iter().find(|d| d.id == drag.id).copied());
    // A compact layout can fold the pane and remove the dragged divider.
    if tiling.resize.is_some() && moving.is_none() {
        tiling.resize = None;
    }
    let tiling = host.tiling();
    let menu = host.menu().and_then(|menu| {
        let position = menu.trigger.position(
            &geometry.panes,
            viewport,
            audio_toolkit_theme::interface_scale(window),
        )?;
        Some(audio_toolkit_ui::popup_at(position, menu.view.clone()))
    });
    let panes = container(host, &geometry.panes)
        .absolute()
        .inset_0()
        .children(
            geometry
                .panes
                .into_iter()
                .map(|(tile, rect)| frame::frame(host, tile, rect, window, cx)),
        );
    div()
        .relative()
        .flex_1()
        .min_h_0()
        .mx(ui(GUTTER))
        .child(panes)
        .when(tiling.layout.focused.is_none(), |s| {
            s.child(host.empty_layout(cx))
        })
        .children(
            geometry
                .dividers
                .into_iter()
                .map(|divider| host.divider(divider, cx)),
        )
        .when_some(moving, |s, divider| {
            s.child(host.resize_layer(divider, viewport, cx))
        })
        .when_some(tiling.docking.as_ref(), |s, drag| {
            s.child(drag.layer(viewport, cx))
        })
        .children(menu)
}

impl Viewport {
    fn drag_layer(self) -> Div {
        div()
            .absolute()
            .left(ui(-GUTTER))
            .right(ui(-GUTTER))
            .top(ui(-self.top))
            .bottom(ui(-self.bottom))
            .occlude()
    }
}
