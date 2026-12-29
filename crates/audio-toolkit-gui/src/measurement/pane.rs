use super::MeasurementWorkspace;
use audio_toolkit_tiling::{
    header, Axis, Host, Layout, MenuTrigger, OpenMenu, Pane, Preset, Rect, Tile, TileId, Tiling,
};
use audio_toolkit_ui::{MenuSpec, OpenDropdown};
use gpui::{div, prelude::*, Context, Div, FocusHandle, Stateful, Window};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum View {
    Magnitude,
    Impulse,
    Capture,
    Project,
    Inspector,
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
        audio_toolkit_shell::controls_divider,
        [response, leaf(Capture)],
    )
    .compact_minimum(audio_toolkit_shell::COMPACT_CONTROLS);
    let history = Preset::split(
        "History",
        Axis::Y,
        [90., 190.],
        |_, bounds| bounds.h * 0.32,
        [leaf(Project), leaf(Inspector)],
    );
    let workspace = Preset::split(
        "Project",
        Axis::X,
        [205., 560.],
        |viewport, _| (viewport.width * 0.20).clamp(242., 300.),
        [history, controls],
    );
    Layout::new(workspace, TileId(Magnitude as usize))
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
    const ALL: &'static [Self] = &[
        Self::Magnitude,
        Self::Impulse,
        Self::Capture,
        Self::Project,
        Self::Inspector,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Magnitude => "Magnitude",
            Self::Impulse => "Impulse",
            Self::Capture => "Capture",
            Self::Project => "Project",
            Self::Inspector => "Inspector",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Magnitude => "magnitude",
            Self::Impulse => "impulse",
            Self::Capture => "capture",
            Self::Project => "project",
            Self::Inspector => "inspector",
        }
    }

    fn extend_under_header(self) -> bool {
        matches!(self, Self::Magnitude | Self::Impulse)
    }
}

impl audio_toolkit_tiling::DropdownHost for MeasurementWorkspace {
    fn open_dropdown(&self) -> Option<&(TileId, OpenDropdown)> {
        self.dropdown.as_ref()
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

    fn menu(&self) -> Option<&OpenMenu> {
        self.menu.as_ref()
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
        self.menu = Some(OpenMenu::new(trigger, spec, run, window, cx));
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
            View::Project => frame.child(self.project_tree(tile.id, rect, window, cx)),
            View::Inspector => frame.child(self.inspector(tile.id, rect.w, cx)),
            View::Capture => frame.child(self.panel(tile.id, rect.w, window, cx)),
            View::Magnitude => frame.child(self.magnitude(tile, cx)),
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
            View::Capture if rect.w <= header::COMPACT_WIDTH => head.child(div().flex_1()),
            View::Capture => head
                .when_some(self.project.setup().duration_seconds(), |head, duration| {
                    head.child(header::badge(format!("{duration:.3} s")))
                }),
            View::Project => head.child(header::badge(match self.project.sweeps().len() {
                1 => "1 sweep".to_owned(),
                count => format!("{count} sweeps"),
            })),
            View::Inspector => head.child(header::badge(
                self.project
                    .selection()
                    .map_or_else(String::new, |id| self.project.label(id)),
            )),
            _ => self.plot_header(head, tile, rect.w, cx),
        }
    }
}
