use crate::{
    chrome,
    comparison::Comparison,
    controls,
    divider::Resize,
    layout::{Rect, TileId},
    metrics::GUTTER,
    workspace::{Rename, Workspace},
    CloseWindow,
};
use gpui::{
    div, prelude::*, px, Bounds, Context, Div, FocusHandle, IntoElement, Pixels, Render, Window,
};
use std::rc::Rc;

type LayoutObserver = Rc<dyn Fn(&'static str, Bounds<Pixels>)>;

/// One window shares its comparison and transport across all layouts.
pub struct AudioToolkitApp {
    pub(crate) workspace: Workspace,
    pub(crate) comparison: Rc<Comparison>,
    pub(crate) transport: controls::Transport,
    pub(crate) history: crate::history::History,
    pub(crate) docking: Option<crate::docking::DockDrag>,
    pub(crate) tile_menu: Option<crate::tile_menu::TileMenu>,

    pub(crate) focus_handle: FocusHandle,
    pub(crate) title: chrome::TitleBar,
    pub(crate) tree: crate::project::ProjectTree,
    pub(crate) dropdown: Option<(TileId, audio_toolkit_ui::OpenDropdown)>,
    pub(crate) drag: Option<controls::Drag>,
    pub(crate) delay_edit: Option<controls::DelayEdit>,
    pub(crate) resize: Option<Resize>,
    pub(crate) picker: Option<TileId>,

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
        audio_toolkit_ui::theme::load_fonts(cx);
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        let workspace = Workspace::default();
        window.set_window_title(&workspace.title());
        cx.observe_window_bounds(window, |this, _, cx| {
            if this.dropdown.is_some()
                || this.tile_menu.is_some()
                || this.docking.is_some()
                || this.picker.is_some()
            {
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
            docking: None,
            tile_menu: None,
            focus_handle,
            title: chrome::TitleBar::new(cx.focus_handle()),
            tree: crate::project::ProjectTree::default(),
            dropdown: None,
            drag: None,
            delay_edit: None,
            reserve_window_controls,
            layout_observer: None,
            resize: None,
            picker: None,
        }
    }

    fn bind_actions(&self, root: Div, cx: &mut Context<Self>) -> Div {
        root.on_action(|_: &CloseWindow, window, _| window.remove_window())
            .on_action(cx.listener(|this, _: &chrome::CaptureTrace, _, cx| this.capture_trace(cx)))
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
                let layout = this.workspace.layout_mut();
                if let Some(id) = layout.focused {
                    layout.toggle_maximize(id);
                }
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &chrome::ResetLayout, _, cx| {
                this.workspace.reset();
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

    fn key_down(
        &mut self,
        event: &gpui::KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.title.is_editing() || self.delay_edit.is_some() || self.dropdown.is_some() {
            return;
        }
        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;
        if self.tile_menu.is_some() {
            self.tile_menu_key(key, window, cx);
            cx.stop_propagation();
            return;
        }
        if self.docking.is_some() {
            if key == "escape" {
                self.docking = None;
                cx.notify();
            }
            cx.stop_propagation();
            return;
        }
        if key == "z" && (modifiers.platform || modifiers.control) && !modifiers.shift {
            self.undo_layout(cx);
            cx.stop_propagation();
            return;
        }
        if key == "tab" && !modifiers.control && !modifiers.platform && !modifiers.alt {
            if modifiers.shift {
                window.focus_prev(cx);
            } else {
                window.focus_next(cx);
            }
            cx.stop_propagation();
            return;
        }
        if event.is_held || modifiers.modified() {
            return;
        }
        match key {
            "escape" => {
                if self.resize.take().is_some()
                    || self.picker.take().is_some()
                    || self.cancel_drag(cx)
                {
                    cx.notify();
                    return;
                }
                if self.workspace.layout_mut().maximized.take().is_some() {
                    cx.notify();
                    return;
                }
                self.edit(cx, |c| c.pinned = false);
            }
            _ if self.picker.is_some() || self.drag.is_some() => return,
            "c" => self.capture_trace(cx),
            "space"
                if self.focus_handle.is_focused(window)
                    || self.title.tabs_focus.is_focused(window) =>
            {
                self.toggle_pause(cx)
            }
            _ => return,
        }
        cx.stop_propagation();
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
        self.docking = None;
        self.resize = None;
        self.tile_menu = None;
        self.picker = None;
        self.dropdown = None;
    }

    pub(crate) fn undo_layout(&mut self, cx: &mut Context<Self>) {
        self.clear_tile_interactions();
        self.workspace.undo();
        cx.notify();
    }
}

impl Render for AudioToolkitApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let size = window.viewport_size();
        let workspace = Rect::workspace(size.width.into(), size.height.into());
        let geometry = self.workspace.layout().geometry(workspace);
        let panes = self
            .layout_group(geometry.panes.iter().map(|(tile, _)| tile.pane.key()))
            .absolute()
            .inset_0()
            .children(
                geometry
                    .panes
                    .into_iter()
                    .map(|(tile, rect)| self.pane(tile, rect, window, cx)),
            );
        let content = div()
            .relative()
            .flex_1()
            .min_h_0()
            .mx(px(GUTTER))
            .child(panes)
            .when(self.workspace.layout().focused.is_none(), |s| {
                s.child(self.empty_layout(cx))
            })
            .children(
                geometry
                    .dividers
                    .into_iter()
                    .map(|divider| self.divider(divider, cx)),
            )
            .when_some(self.resize, |s, resize| {
                s.child(self.resize_layer(resize, cx))
            })
            .when_some(self.docking.as_ref(), |s, drag| {
                s.child(drag.layer(workspace, cx))
            })
            .when_some(self.tile_menu.as_ref(), |s, menu| s.child(menu.render(cx)));
        let root = self.layout_group(["titlebar", "workspace", "footer"]);
        self.bind_actions(audio_toolkit_ui::theme::root_style(root), cx)
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::key_down))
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
                self.workspace.can_undo(),
                self.workspace.layout().maximized.is_some(),
                self.comparison.pinned,
                self.transport.status(),
                cx,
            ))
    }
}

// GPUI only records debug selector bounds in debug builds.
#[cfg(all(test, debug_assertions))]
mod tests;
