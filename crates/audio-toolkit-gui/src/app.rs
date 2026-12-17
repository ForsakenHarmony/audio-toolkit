use crate::{
    chrome,
    comparison::Comparison,
    controls,
    divider::Resize,
    layout::{Pane, Rect},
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
    pub(crate) banding: u8,

    pub(crate) focus_handle: FocusHandle,
    pub(crate) title: chrome::TitleBar,
    pub(crate) tree: crate::project::ProjectTree,
    pub(crate) dropdown: Option<audio_toolkit_ui::OpenDropdown>,
    pub(crate) drag: Option<controls::Drag>,
    pub(crate) delay_edit: Option<controls::DelayEdit>,
    pub(crate) resize: Option<Resize>,
    pub(crate) picker: Option<Pane>,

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
            if this.dropdown.take().is_some() {
                cx.notify();
            }
        })
        .detach();
        Self {
            workspace,
            comparison: Rc::new(Comparison::default()),
            transport: controls::Transport::default(),
            history: crate::history::History::new(),
            banding: 12,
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
                layout.toggle_maximize(layout.focused);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &chrome::ResetLayout, _, cx| {
                this.workspace.reset();
                this.resize = None;
                this.picker = None;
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
                self.workspace.layout_mut().maximized = None;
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

    pub(crate) fn swap(&mut self, from: Pane, to: Pane, cx: &mut Context<Self>) {
        self.workspace.layout_mut().swap(from, to);
        cx.notify();
    }
}

impl Render for AudioToolkitApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let size = window.viewport_size();
        let workspace = Rect::workspace(size.width.into(), size.height.into());
        let geometry = self.workspace.layout().geometry(workspace);
        let panes = self
            .layout_group(geometry.panes.iter().map(|(pane, _)| pane.key()))
            .absolute()
            .inset_0()
            .children(
                geometry
                    .panes
                    .into_iter()
                    .map(|(pane, rect)| self.pane(pane, rect, window, cx)),
            );
        let content = div()
            .relative()
            .flex_1()
            .min_h_0()
            .mx(px(GUTTER))
            .child(panes)
            .children(
                geometry
                    .dividers
                    .into_iter()
                    .map(|divider| self.divider(divider, cx)),
            )
            .when_some(self.resize, |s, resize| {
                s.child(self.resize_layer(resize, cx))
            });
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
                self.workspace.layout().focused.name(),
                self.comparison.pinned,
                self.transport.status(),
            ))
    }
}

// GPUI only records debug selector bounds in debug builds.
#[cfg(all(test, debug_assertions))]
mod tests;
