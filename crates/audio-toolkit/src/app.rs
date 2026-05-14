use gpui::{
    div, prelude::*, px, relative, rgb, Context, FocusHandle, IntoElement, Render, SharedString,
    Window, WindowControlArea,
};

use crate::components::{PanelFrame, WindowsWindowControls, WorkspaceTab};
use crate::theme;
use crate::CloseWindow;

pub struct AudioToolkitApp {
    focus_handle: FocusHandle,
    active_tab: usize,
}

impl AudioToolkitApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);

        Self {
            focus_handle,
            active_tab: 0,
        }
    }

    fn workspace_tab(
        &self,
        label: impl Into<SharedString>,
        index: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active = self.active_tab == index;
        let background = if active {
            theme::TAB_ACTIVE_BACKGROUND
        } else {
            theme::WORKSPACE_BAR_BACKGROUND
        };

        div()
            .id(format!("workspace-tab-{index}"))
            .flex()
            .items_center()
            .justify_center()
            .h(px(24.0))
            .rounded(px(theme::CONTROL_RADIUS))
            .bg(rgb(background))
            .hover(|style| {
                if active {
                    style.bg(rgb(theme::TAB_ACTIVE_BACKGROUND))
                } else {
                    style.bg(rgb(theme::TAB_INACTIVE_BACKGROUND))
                }
            })
            .cursor_pointer()
            .on_click(cx.listener(move |this: &mut Self, _event, _window, cx| {
                this.active_tab = index;
                cx.notify();
            }))
            .child(WorkspaceTab::new(label, active))
    }

    fn workspace_plus_button(&self) -> impl IntoElement {
        div()
            .id("workspace-tab-plus")
            .flex()
            .items_center()
            .justify_center()
            .h(px(24.0))
            .rounded(px(theme::CONTROL_RADIUS))
            .bg(rgb(theme::WORKSPACE_BAR_BACKGROUND))
            .hover(|style| style.bg(rgb(theme::TAB_INACTIVE_BACKGROUND)))
            .cursor_pointer()
            .on_click(|_, _, _| {})
            .child(WorkspaceTab::new("+", false))
    }
}

impl Render for AudioToolkitApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .on_action(|_: &CloseWindow, window, _| {
                window.remove_window();
            })
            .track_focus(&self.focus_handle)
            .size_full()
            .font_family("Inter")
            .bg(rgb(theme::WINDOW_SURFACE))
            .child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .bg(rgb(theme::WINDOW_SURFACE))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_4()
                            .h(px(theme::TITLE_BAR_HEIGHT))
                            .px_2()
                            .py_1()
                            .when(cfg!(target_os = "macos"), |this| {
                                this.pl(px(theme::MAC_TRAFFIC_LIGHT_PADDING))
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .h(px(24.0))
                                    .text_xs()
                                    .line_height(relative(1.))
                                    .text_color(rgb(theme::TEXT_SECONDARY))
                                    .window_control_area(WindowControlArea::Drag)
                                    .child("*Untitled"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .h(px(24.0))
                                    .flex_none()
                                    .gap_0p5()
                                    .rounded(px(theme::CONTROL_RADIUS))
                                    .bg(rgb(theme::WORKSPACE_BAR_BACKGROUND))
                                    .child(self.workspace_tab("Measure", 0, cx))
                                    .child(self.workspace_tab("Process", 1, cx))
                                    .child(self.workspace_tab("Simulate", 2, cx))
                                    .child(self.workspace_tab("Live", 3, cx))
                                    .child(self.workspace_plus_button()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .h(px(24.0))
                                    .window_control_area(WindowControlArea::Drag),
                            )
                            .child(div().when(cfg!(target_os = "windows"), |this| {
                                this.child(WindowsWindowControls::new(px(theme::TITLE_BAR_HEIGHT)))
                            })),
                    )
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .child(div().h(px(2.0)).flex_none())
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .gap_1()
                                    .child(
                                        div()
                                            .flex_1()
                                            .flex()
                                            .flex_col()
                                            .gap_1()
                                            .child(PanelFrame::new("Magnitude"))
                                            .child(PanelFrame::new("Magnitude"))
                                            .child(PanelFrame::new("Magnitude")),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .flex()
                                            .flex_col()
                                            .gap_1()
                                            .child(PanelFrame::new("Magnitude"))
                                            .child(PanelFrame::new("Magnitude")),
                                    ),
                            )
                            .child(div().h(px(2.0)).flex_none())
                            .child(
                                div()
                                    .h(px(theme::FOOTER_HEIGHT))
                                    .bg(rgb(theme::WINDOW_SURFACE)),
                            ),
                    ),
            )
    }
}
