mod menu;
use crate::{
    comparison::Comparison,
    demo::{ANGLES, LISTENING},
    AudioToolkitApp,
};
use audio_toolkit_theme::{ui, THEME};
use audio_toolkit_ui::{
    dim_tree_content, tree_action, tree_actions, tree_branch, tree_folder, tree_header, tree_item,
    tree_row, tree_value, visibility_toggle, TREE_VALUE_GAP,
};
use gpui::{div, prelude::*, rgb, ClickEvent, Context, Div, IntoElement};

const SCROLL_GUTTER: f32 = 7.;
const ROW_INSET: f32 = 3.;

#[derive(Default)]
pub(crate) struct ProjectTree {
    scroll: gpui::ScrollHandle,
    collapsed: std::collections::HashSet<Folder>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Folder {
    Project,
    Live,
    Measurements,
    Horizontal,
    Listening,
    Captured,
}

impl AudioToolkitApp {
    pub(crate) fn capture_live(&mut self, cx: &mut Context<Self>) {
        self.edit(cx, Comparison::capture);
        // Reveal the new take even when the project tree is in another layout.
        for folder in [Folder::Project, Folder::Measurements, Folder::Captured] {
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
        let header = tree_header(SCROLL_GUTTER + ROW_INSET, TREE_VALUE_GAP)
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
            .child(self.folder(Folder::Captured, "Captured measurements", saved, cx));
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
            // Capturing scrolls to the new take. Release the old eye before it leaves view.
            .on_action(
                cx.listener(|this, _: &crate::chrome::CaptureLive, window, cx| {
                    window.focus(&this.focus_handle, cx);
                    cx.propagate();
                }),
            )
            .when(compact, |tree| tree.text_size(ui(THEME.font.compact)))
            .flex_1()
            .min_h_0()
            .pr(ui(SCROLL_GUTTER))
            .child(self.folder(
                Folder::Project,
                self.workspace.project().unwrap_or("No project").to_owned(),
                content,
                cx,
            ));
        let action = |label: &'static str, run: fn(&mut Comparison)| {
            tree_action(label, label)
                .on_click(cx.listener(move |this, _, _, cx| this.edit(cx, run)))
        };
        let buttons = tree_actions()
            .child(action("Solo", Comparison::solo))
            .child(action("Show all", Comparison::show_all))
            .child(div().flex_1())
            .child(action("Live only", Comparison::live_only));
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(header)
            .child(audio_toolkit_ui::tracked_scrollable(
                tree,
                &self.tree.scroll,
            ))
            .child(buttons)
    }

    fn folder(
        &self,
        id: Folder,
        name: impl Into<gpui::SharedString>,
        content: Div,
        cx: &mut Context<Self>,
    ) -> Div {
        let collapsed = self.tree.collapsed.contains(&id);
        let folder = tree_folder(("folder", id as usize), name, !collapsed, false).on_click(
            cx.listener(move |this, _, _, cx| {
                if !this.tree.collapsed.remove(&id) {
                    this.tree.collapsed.insert(id);
                }
                cx.notify();
            }),
        );
        div()
            .child(folder)
            .when(!collapsed, |el| el.child(tree_branch(content)))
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
            .bg(rgb(state.trace_color(id)))
            .flex_none()
            .when(a || b, |el| {
                el.size(ui(14.))
                    .text_size(ui(THEME.font.small))
                    .text_color(rgb(THEME.colors.panel))
                    .font_weight(THEME.font.bold)
                    .text_center()
                    .rounded(ui(THEME.radius.control))
                    .child(if a { "A" } else { "B" })
            })
            .when(!a && !b, |el| el.w(ui(4.)).h(ui(12.)));
        let file = tree_item(
            ("file", id),
            trace.name.to_string(),
            a || b,
            a,
            TREE_VALUE_GAP,
        )
        .debug_selector(move || format!("trace-{id}"))
        .when(!visible, dim_tree_content)
        .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
            this.edit(cx, |c| c.choose(id, event.modifiers().shift));
        }))
        .child(badge)
        .child(div().flex_1().truncate().child(trace.name.to_string()))
        .child(
            tree_value(54.)
                .text_color(rgb(THEME.colors.label))
                .child(format!("{:.2} ms", trace.arrival)),
        );
        let eye = visibility_toggle(
            id,
            &trace.name,
            visible,
            cx.listener(move |this, _, _, cx| this.edit(cx, |c| c.toggle(id))),
        )
        .reveal_in(&self.tree.scroll);
        tree_row(alternate, a)
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                    this.workspace.tiling_mut().focus(tile);
                    this.open_trace_menu(id, event.position, window, cx);
                }),
            )
            .pr(ui(ROW_INSET))
            .child(file)
            .child(eye)
    }
}
