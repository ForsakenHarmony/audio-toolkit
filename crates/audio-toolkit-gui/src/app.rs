use crate::{
    chrome,
    comparison::Comparison,
    controls,
    layout::{viewport, Pane, Rect, Tile, TileId},
    workspace::{Rename, Workspace},
    CloseWindow,
};
use audio_toolkit_tiling::{Host, MenuTrigger, Pane as _, Tiling};
use gpui::{
    div, prelude::*, Bounds, Context, Div, FocusHandle, IntoElement, Pixels, Render, Window,
};
use std::rc::Rc;

type LayoutObserver = Rc<dyn Fn(&'static str, Bounds<Pixels>)>;

/// One window shares its comparison and transport across all layouts.
pub struct AudioToolkitApp {
    pub(crate) workspace: Workspace,
    pub(crate) comparison: Rc<Comparison>,
    pub(crate) transport: controls::Transport,
    pub(crate) history: crate::history::History,
    pub(crate) menu: Option<crate::menu::OpenMenu>,

    pub(crate) focus_handle: FocusHandle,
    pub(crate) title: chrome::TitleBar,
    pub(crate) tree: crate::project::ProjectTree,
    pub(crate) dropdown: Option<(TileId, audio_toolkit_ui::OpenDropdown)>,
    pub(crate) drag: Option<controls::Drag>,
    pub(crate) delay_edit: Option<controls::DelayEdit>,

    reserve_window_controls: bool,
    layout_observer: Option<LayoutObserver>,
}

impl AudioToolkitApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::start_demo(cx);
        Self::workspace_view(window, cx, cfg!(target_os = "macos"))
    }

    /// The prototype reference is frozen on frame zero and excludes OS window controls.
    pub fn for_visual_test(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::workspace_view(window, cx, false)
    }

    fn workspace_view(
        window: &mut Window,
        cx: &mut Context<Self>,
        reserve_window_controls: bool,
    ) -> Self {
        crate::shortcuts::install(cx);
        audio_toolkit_ui::theme::load_fonts(cx);
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        let workspace = Workspace::default();
        window.set_window_title(&workspace.title());
        cx.observe_window_bounds(window, |this, window, cx| {
            if this.menu.is_some() {
                window.focus(&this.focus_handle, cx);
            }
            if this.dropdown.is_some() || this.menu.is_some() || this.tiling().dragging() {
                this.clear_tile_interactions();
                cx.notify();
            }
        })
        .detach();
        Self {
            workspace,
            comparison: Rc::new(Comparison::default()),
            transport: controls::Transport::default(),
            history: crate::history::History::new(),
            menu: None,
            focus_handle,
            title: chrome::TitleBar::new(cx.focus_handle()),
            tree: crate::project::ProjectTree::default(),
            dropdown: None,
            drag: None,
            delay_edit: None,
            reserve_window_controls,
            layout_observer: None,
        }
    }

    fn bind_actions(&self, root: Div, cx: &mut Context<Self>) -> Div {
        root.on_action(|_: &CloseWindow, window, _| window.remove_window())
            .on_action(cx.listener(|this, _: &chrome::CaptureTrace, _, cx| this.capture_trace(cx)))
            .on_action(cx.listener(|this, _: &chrome::TogglePause, _, cx| this.toggle_pause(cx)))
            .on_action(cx.listener(|this, _: &chrome::UndoLayout, _, cx| this.undo_layout(cx)))
            .on_action(
                cx.listener(|this, _: &chrome::SoloSelected, _, cx| {
                    this.edit(cx, Comparison::solo)
                }),
            )
            .on_action(
                cx.listener(|this, _: &chrome::LiveOnly, _, cx| {
                    this.edit(cx, Comparison::live_only)
                }),
            )
            .on_action(
                cx.listener(|this, _: &chrome::ShowAll, _, cx| this.edit(cx, Comparison::show_all)),
            )
            .on_action(cx.listener(|this, _: &chrome::ReturnToLatest, _, cx| {
                this.history.back = 0.;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &chrome::ToggleMaximize, _, cx| {
                this.tiling_mut().toggle_maximize();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &chrome::ResetLayout, _, cx| {
                this.tiling_mut().reset();
                this.clear_tile_interactions();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &chrome::RenameProject, window, cx| {
                this.begin_rename(Rename::Project, window, cx);
            }))
            .on_action(cx.listener(|this, _: &chrome::RemoveLayout, window, cx| {
                this.workspace.remove();
                this.layout_changed(window, cx);
            }))
    }

    /// Report named pane bounds in logical pixels after layout.
    pub fn with_layout_observer(
        mut self,
        observer: impl Fn(&'static str, Bounds<Pixels>) + 'static,
    ) -> Self {
        self.layout_observer = Some(Rc::new(observer));
        self
    }

    fn layout_group(&self, names: impl IntoIterator<Item = &'static str>) -> Div {
        let Some(observer) = self.layout_observer.clone() else {
            return div();
        };
        let names = names.into_iter().collect::<Vec<_>>();
        div().on_children_prepainted(move |bounds, _, _| {
            assert_eq!(bounds.len(), names.len());
            for (&name, bounds) in names.iter().zip(bounds) {
                observer(name, bounds);
            }
        })
    }

    pub(crate) fn edit(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Comparison)) {
        change(Rc::make_mut(&mut self.comparison));
        cx.notify();
    }

    pub(crate) fn clear_tile_interactions(&mut self) {
        self.tiling_mut().cancel_drag();
        self.menu = None;
        self.dropdown = None;
    }

    fn undo_layout(&mut self, cx: &mut Context<Self>) {
        self.clear_tile_interactions();
        self.tiling_mut().undo();
        cx.notify();
    }
}

impl Render for AudioToolkitApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let size = window.viewport_size();
        let viewport = viewport(size.width.into(), size.height.into());
        let content = audio_toolkit_tiling::surface(
            self,
            viewport,
            |panes| self.layout_group(panes.iter().map(|(tile, _)| tile.pane.key())),
            window,
            cx,
        )
        .when_some(self.menu.as_ref(), |s, menu| s.child(menu.view.clone()));
        let root = self.layout_group(["titlebar", "workspace", "footer"]);
        let root = self.bind_actions(audio_toolkit_ui::theme::root_style(root), cx);
        self.bind_shortcuts(root, window, cx)
            .track_focus(&self.focus_handle)
            .when_some(self.drag, |root, drag| self.track_drag(root, drag, cx))
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(self.titlebar(self.reserve_window_controls, window, cx))
            .child(content)
            .child(chrome::footer(
                self.workspace
                    .layout()
                    .active()
                    .map_or("No tiles", |t| t.pane.name()),
                self.tiling().can_undo(),
                self.workspace.layout().maximized().is_some(),
                self.comparison.pinned,
                self.transport.status(),
                cx,
            ))
    }
}

// GPUI only records debug selector bounds in debug builds.
#[cfg(all(test, debug_assertions))]
mod tests;

impl Host for AudioToolkitApp {
    type Pane = Pane;

    fn tiling(&self) -> &Tiling<Pane> {
        self.workspace.tiling()
    }

    fn tiling_mut(&mut self) -> &mut Tiling<Pane> {
        self.workspace.tiling_mut()
    }

    fn focus_handle(&self) -> &FocusHandle {
        &self.focus_handle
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
        spec: audio_toolkit_ui::MenuSpec<A>,
        run: impl Fn(&mut Self, A, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_popup(Some(trigger), spec, run, window, cx);
    }

    fn body(
        &self,
        frame: gpui::Stateful<Div>,
        tile: Tile,
        rect: Rect,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        self.pane(frame, tile, rect, window, cx)
    }

    fn header_controls(&self, head: Div, tile: Tile, rect: Rect, cx: &mut Context<Self>) -> Div {
        self.header(head, tile, rect, cx)
    }
}
