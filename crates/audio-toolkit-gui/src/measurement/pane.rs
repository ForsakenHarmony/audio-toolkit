use super::MeasurementWorkspace;
use audio_toolkit_tiling::{Host, MenuTrigger, OpenMenu, Pane, Rect, Tile, Tiling};
use audio_toolkit_ui::{empty_state, MenuSpec};
use gpui::{div, prelude::*, Context, Div, FocusHandle, Stateful, Window};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Measurements;

impl Pane for Measurements {
    type Settings = ();
    const ALL: &'static [Self] = &[Measurements];

    fn name(self) -> &'static str {
        "Measurements"
    }

    fn key(self) -> &'static str {
        "measurements"
    }
}

impl Host for MeasurementWorkspace {
    type Pane = Measurements;

    fn tiling(&self) -> &Tiling<Measurements> {
        self.workspace.tiling()
    }

    fn tiling_mut(&mut self) -> &mut Tiling<Measurements> {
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
        self.menu = Some(OpenMenu::new(Some(trigger), spec, run, window, cx));
    }

    fn body(
        &self,
        frame: Stateful<Div>,
        _: Tile<Measurements>,
        _: Rect,
        _: &Window,
        _: &mut Context<Self>,
    ) -> Stateful<Div> {
        frame.child(
            empty_state(
                include_bytes!("../../assets/waveform.svg"),
                "No measurements yet",
            )
            .debug_selector(|| "empty-measurement".into())
            .border_0()
            .flex_1(),
        )
    }

    fn header_controls(
        &self,
        head: Div,
        _: Tile<Measurements>,
        _: Rect,
        _: &mut Context<Self>,
    ) -> Div {
        head.child(div().flex_1())
    }
}
