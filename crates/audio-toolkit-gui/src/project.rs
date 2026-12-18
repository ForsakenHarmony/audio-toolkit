mod menu;
use crate::plots::trace_color;
use crate::{
    comparison::Comparison,
    demo::{ANGLES, LISTENING},
    AudioToolkitApp,
};
use audio_toolkit_ui::theme::THEME;
use gpui::{div, prelude::*, px, rgb, svg, ClickEvent, Context, Div, IntoElement};
use menu::TraceMenu;

#[derive(Default)]
pub(crate) struct ProjectTree {
    scroll: gpui::ScrollHandle,
    collapsed: std::collections::HashSet<Folder>,
    menu: Option<TraceMenu>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Folder {
    Project,
    Live,
    Measurements,
    Horizontal,
    Listening,
    Saved,
}

const EYE: &[u8] = include_bytes!("../assets/icons/visible.svg");
const HIDDEN: &[u8] = include_bytes!("../assets/icons/hidden.svg");

fn row() -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(px(18.))
        .whitespace_nowrap()
}

impl AudioToolkitApp {
    pub(crate) fn capture_trace(&mut self, cx: &mut Context<Self>) {
        self.edit(cx, Comparison::capture);
        // Reveal the new take even when the project tree is in another layout.
        for folder in [Folder::Project, Folder::Measurements, Folder::Saved] {
            self.tree.collapsed.remove(&folder);
        }
        self.tree.scroll.scroll_to_bottom();
    }

    pub(crate) fn project(
        &self,
        tile: crate::layout::TileId,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let header = row()
            .pl(px(6.))
            .pr(px(27.))
            .justify_between()
            .font_weight(THEME.font.bold)
            .bg(rgb(THEME.table.tree_heading))
            .border_y_1()
            .border_color(rgb(THEME.colors.base))
            .child("Name")
            .child("Peak");
        let inputs = self.folder(
            Folder::Live,
            "Live inputs",
            div().child(self.leaf(tile, 0, false, cx)),
            cx,
        );
        let angles = div().children(ANGLES.map(|id| self.leaf(tile, id, id % 2 == 0, cx)));
        let seats = div().children(LISTENING.map(|id| self.leaf(tile, id, id % 2 == 1, cx)));
        let saved = div().children(
            self.comparison
                .saved_ids()
                .map(|id| self.leaf(tile, id, id % 2 == 0, cx)),
        );
        let measurements = div()
            .child(self.folder(Folder::Horizontal, "Horizontal · 1 m", angles, cx))
            .child(self.folder(Folder::Listening, "Listening area", seats, cx))
            .child(self.folder(Folder::Saved, "Saved traces", saved, cx));
        let content = div().child(inputs).child(self.folder(
            Folder::Measurements,
            "Measurements",
            measurements,
            cx,
        ));
        let tree = div()
            .id("trace-tree")
            .role(gpui::Role::Tree)
            .aria_label("Project traces")
            .when(compact, |tree| tree.text_size(px(THEME.font.compact)))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.tree.scroll)
            .child(self.folder(Folder::Project, self.workspace.project.clone(), content, cx));
        let action = |label: &'static str, run: fn(&mut Comparison)| {
            row()
                .id(label)
                .px(px(5.))
                .rounded(px(THEME.radius.control))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(THEME.colors.hover)))
                .on_click(cx.listener(move |this, _, _, cx| this.edit(cx, run)))
                .child(label)
        };
        let buttons = row()
            .h(px(21.))
            .bg(rgb(THEME.colors.surface))
            .border_y_1()
            .border_color(rgb(THEME.table.tree_border))
            .px(px(10.))
            .gap(px(7.))
            .child(action("Solo", Comparison::solo))
            .child(action("Show all", Comparison::show_all))
            .child(div().flex_1())
            .child(action("Live only", Comparison::live_only));
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(header)
            .child(tree)
            .child(buttons)
            .when_some(
                self.tree
                    .menu
                    .as_ref()
                    .filter(|_| self.workspace.layout().focused == Some(tile)),
                |el, menu| el.child(menu.render(cx)),
            )
    }

    fn folder(
        &self,
        id: Folder,
        name: impl Into<gpui::SharedString>,
        content: Div,
        cx: &mut Context<Self>,
    ) -> Div {
        let collapsed = self.tree.collapsed.contains(&id);
        let name = name.into();
        div()
            .child(
                row()
                    .id(("folder", id as usize))
                    .role(gpui::Role::TreeItem)
                    .aria_label(name.clone())
                    .aria_expanded(!collapsed)
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(THEME.colors.hover)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.tree.collapsed.remove(&id) {
                            this.tree.collapsed.insert(id);
                        }
                        cx.notify();
                    }))
                    .px(px(4.))
                    .gap(px(5.))
                    .child(
                        div()
                            .w(px(9.))
                            .text_center()
                            .text_color(rgb(THEME.table.tree_arrow))
                            .text_size(px(THEME.font.small))
                            .child(if collapsed { "▸" } else { "▾" }),
                    )
                    .child(div().min_w_0().truncate().child(name)),
            )
            .when(!collapsed, |el| {
                el.child(
                    content
                        .ml(px(7.))
                        .border_l_1()
                        .border_color(rgb(THEME.colors.border))
                        .pl(px(1.)),
                )
            })
    }

    fn leaf(
        &self,
        tile: crate::layout::TileId,
        id: usize,
        alternate: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let state = &self.comparison;
        let trace = state.trace(id);
        let a = state.a() == id;
        let b = state.b() == Some(id);
        let visible = state.visible().any(|i| i == id);
        let badge = div()
            .bg(rgb(trace_color(id)))
            .flex_none()
            .when(a || b, |el| {
                el.size(px(14.))
                    .text_size(px(THEME.font.small))
                    .text_color(rgb(THEME.colors.panel))
                    .font_weight(THEME.font.bold)
                    .text_center()
                    .rounded(px(THEME.radius.control))
                    .child(if a { "A" } else { "B" })
            })
            .when(!a && !b, |el| el.w(px(4.)).h(px(12.)));
        let file = row()
            .id(("file", id))
            .role(gpui::Role::TreeItem)
            .aria_label(trace.name.to_string())
            .aria_selected(a || b)
            .debug_selector(move || format!("trace-{id}"))
            .cursor_pointer()
            .flex_1()
            .min_w_0()
            .pl(px(4.))
            .pr(px(5.))
            .gap(px(5.))
            .when(!visible, |el| {
                el.opacity(THEME.opacity.hidden_trace)
                    .group_hover("leaf", |s| s.opacity(1.))
            })
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                this.edit(cx, |c| c.choose(id, event.modifiers().shift));
            }))
            .child(badge)
            .child(div().flex_1().truncate().child(trace.name.to_string()))
            .child(
                div()
                    .w(px(54.))
                    .flex_none()
                    .border_l_1()
                    .border_color(rgb(THEME.colors.base))
                    .text_size(px(THEME.font.compact))
                    .text_right()
                    .text_color(rgb(THEME.table.tree_time))
                    .child(format!("{:.2} ms", trace.arrival)),
            );
        let eye = row()
            .id(("visibility", id))
            .role(gpui::Role::Button)
            .aria_label(format!("Show {}", trace.name))
            .aria_toggled(visible.into())
            .debug_selector(move || format!("eye-{id}"))
            .w(px(19.))
            .h(px(16.))
            .ml(px(3.))
            .justify_center()
            .cursor_pointer()
            .rounded(px(THEME.radius.small))
            .hover(|s| s.bg(rgb(THEME.colors.hover)))
            .when(!visible, |el| {
                el.opacity(0.).group_hover("leaf", |s| s.opacity(1.))
            })
            .on_click(cx.listener(move |this, _, _, cx| this.edit(cx, |c| c.toggle(id))))
            .child(
                svg()
                    .data(if visible { EYE } else { HIDDEN })
                    .size(px(12.))
                    .text_color(rgb(THEME.colors.text)),
            );
        row()
            .group("leaf")
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                    let focus = cx.focus_handle();
                    window.focus(&focus, cx);
                    this.workspace.layout_mut().focused = Some(tile);
                    this.tree.menu =
                        Some(TraceMenu::new(id, event.position, focus, &this.comparison));
                    cx.notify();
                }),
            )
            .pr(px(3.))
            .when(alternate, |s| s.bg(rgb(THEME.table.tree_alternate)))
            .when(a, |s| {
                s.bg(rgb(THEME.colors.highlight()))
                    .text_color(rgb(THEME.colors.emphasis))
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .h_full()
                            .w(px(2.))
                            .bg(rgb(THEME.colors.accent)),
                    )
            })
            .when(!a, |s| {
                s.hover(|style| style.bg(rgb(THEME.table.tree_hover)))
            })
            .child(file)
            .child(eye)
    }
}
