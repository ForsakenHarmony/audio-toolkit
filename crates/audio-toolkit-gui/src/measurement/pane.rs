use super::MeasurementWorkspace;
use audio_toolkit_theme::THEME;
use audio_toolkit_tiling::{
    Axis, Host, Layout, MenuTrigger, OpenMenu, Pane, Preset, Rect, Tile, TileId, Tiling,
};
use audio_toolkit_ui::{MenuSpec, OpenDropdown};
use gpui::{div, prelude::*, px, rgb, Context, Div, FocusHandle, Stateful, Window};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum View {
    Magnitude,
    Impulse,
    Capture,
}

pub(super) fn layout() -> Layout<View> {
    use View::*;
    let leaf = |view| Preset::leaf(TileId(view as usize), view);
    let response = Preset::split(
        "Response",
        Axis::Y,
        [140., 124.],
        |_, bounds| bounds.h * 0.55,
        [leaf(Magnitude), leaf(Impulse)],
    );
    let controls = Preset::split(
        "Controls",
        Axis::X,
        [350., 204.],
        |viewport, bounds| bounds.w - (viewport.width * 0.2).clamp(249., 310.),
        [response, leaf(Capture)],
    );
    Layout::new(controls, TileId(Magnitude as usize))
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct PlotSettings {
    pub range_db: f32,
    pub duration_ms: Option<u32>,
}

impl Default for PlotSettings {
    fn default() -> Self {
        Self {
            range_db: 18.,
            duration_ms: None,
        }
    }
}

impl Pane for View {
    type Settings = PlotSettings;
    const ALL: &'static [Self] = &[Self::Magnitude, Self::Impulse, Self::Capture];

    fn name(self) -> &'static str {
        match self {
            Self::Magnitude => "Magnitude",
            Self::Impulse => "Impulse",
            Self::Capture => "Capture",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Magnitude => "magnitude",
            Self::Impulse => "impulse",
            Self::Capture => "capture",
        }
    }

    fn extend_under_header(self) -> bool {
        self != Self::Capture
    }
}

impl audio_toolkit_tiling::DropdownHost for MeasurementWorkspace {
    fn open_dropdown(&self) -> Option<(TileId, OpenDropdown)> {
        self.dropdown
    }

    fn set_dropdown(&mut self, menu: Option<(TileId, OpenDropdown)>) {
        self.dropdown = menu;
    }
}

impl Host for MeasurementWorkspace {
    type Pane = View;

    fn tiling(&self) -> &Tiling<View> {
        self.workspace.tiling()
    }

    fn tiling_mut(&mut self) -> &mut Tiling<View> {
        self.workspace.tiling_mut()
    }

    fn focus_handle(&self) -> &FocusHandle {
        &self.focus
    }

    fn menu_open(&self, trigger: MenuTrigger) -> bool {
        self.menu
            .as_ref()
            .is_some_and(|menu| menu.trigger == Some(trigger))
    }

    fn dismiss_menu(&mut self) {
        self.menu = None;
        self.dropdown = None;
        self.drag = None;
    }

    fn show_menu<A: Copy + 'static>(
        &mut self,
        trigger: MenuTrigger,
        spec: MenuSpec<A>,
        run: impl Fn(&mut Self, A, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tiling_mut().cancel_drag();
        self.dismiss_menu();
        self.menu = Some(OpenMenu::new(Some(trigger), spec, run, window, cx));
    }

    fn body(
        &self,
        frame: Stateful<Div>,
        tile: Tile<View>,
        rect: Rect,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        match tile.pane {
            View::Capture => frame.child(self.panel(tile.id, window, cx)),
            View::Magnitude => frame.child(self.magnitude(tile, rect, cx)),
            View::Impulse => frame.child(self.impulse(tile)),
        }
    }

    fn header_controls(
        &self,
        head: Div,
        tile: Tile<View>,
        rect: Rect,
        cx: &mut Context<Self>,
    ) -> Div {
        match tile.pane {
            View::Capture if rect.w <= audio_toolkit_tiling::header::COMPACT_WIDTH => {
                head.child(div().flex_1())
            }
            View::Capture => head.child(
                div()
                    .flex_1()
                    .text_right()
                    .pr(px(6.))
                    .text_color(rgb(THEME.colors.muted))
                    .child(format!("{:.3} s", self.project.setup.duration_seconds())),
            ),
            _ => self.plot_header(head, tile, rect.w, cx),
        }
    }
}
