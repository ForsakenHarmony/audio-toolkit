use crate::{
    tile_menu::{MenuTrigger, TileMenu},
    Host, Pane, Rect, Tile, Viewport, TILE_HEADER_HEIGHT,
};
use audio_toolkit_theme::THEME;
use gpui::{div, prelude::*, px, rgb, svg, Context, Div, IntoElement};

const DOWN: &[u8] = include_bytes!("../assets/icons/pane-down.svg");

pub const COMPACT_WIDTH: f32 = 180.;

pub fn row() -> Div {
    div().flex().items_center().h(px(18.)).whitespace_nowrap()
}

pub fn badge(label: impl IntoElement) -> Div {
    div()
        .flex_1()
        .text_right()
        .pr(px(6.))
        .text_color(rgb(THEME.colors.muted))
        .min_w_0()
        .truncate()
        .child(label)
}

pub fn setting(value: &'static str) -> Div {
    compact_setting(value).px(px(3.))
}

pub fn compact_setting(value: &'static str) -> Div {
    row()
        .gap(px(4.))
        .rounded(px(THEME.radius.control))
        .child(value)
        .child(down(false))
}

fn down(active: bool) -> impl IntoElement {
    svg()
        .data(DOWN)
        .size(px(9.))
        .flex_none()
        .text_color(rgb(if active {
            THEME.colors.accent
        } else {
            THEME.colors.muted
        }))
}

fn grip() -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .children((0..3).map(|_| {
            div().flex().gap(px(2.)).children((0..2).map(|_| {
                div()
                    .size(px(2.))
                    .rounded_full()
                    .bg(rgb(THEME.colors.faint))
            }))
        }))
}

impl<H: Host> Header for H {}
pub(crate) trait Header: Host {
    fn header(
        &self,
        tile: Tile<Self::Pane>,
        rect: Rect,
        viewport: Viewport,
        cx: &mut Context<Self>,
    ) -> Div {
        let pane = tile.pane;
        let id = tile.id;
        let active = self.tiling().layout().focused == Some(id);
        let max = self.tiling().layout().maximized.is_some();
        let grip = row()
            .id(("grip", id.0))
            .debug_selector(move || format!("grip-{}", pane.key()))
            .w(px(16.))
            .flex_none()
            .justify_center()
            .child(grip())
            .when(!max, |s| {
                s.cursor_grab().on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(move |this, e: &gpui::MouseDownEvent, _, cx| {
                        if e.click_count == 1 {
                            this.tiling_mut().begin_dock(tile, e.position);
                            cx.notify();
                        }
                    }),
                )
            });
        let picking = self.menu_open(MenuTrigger::Picker(id));
        let name = row()
            .id(("name", id.0))
            .debug_selector(move || format!("name-{}", pane.key()))
            .h_full()
            .gap(px(5.))
            .pl(px(2.))
            .pr(px(6.))
            .min_w(px(pane.title_min_width(rect.w)))
            .rounded(px(THEME.radius.control))
            .child(div().min_w_0().truncate().child(pane.name()))
            .child(down(active));
        let name = audio_toolkit_ui::menu_trigger(
            name,
            format!("{} tile type", pane.name()),
            picking,
            move |this, _, window, cx| this.open_picker(tile, rect, viewport, window, cx),
            cx,
        );
        let head = row()
            .absolute()
            .top_0()
            .left_0()
            .w_full()
            .h(px(TILE_HEADER_HEIGHT))
            .occlude()
            .px(px(3.))
            .child(grip)
            .child(name)
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(move |this, e: &gpui::MouseDownEvent, window, cx| {
                    window.prevent_default();
                    this.open_tile_menu(tile, e.position, false, window, cx);
                }),
            )
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                    if event.click_count == 2 {
                        this.tiling_mut().layout.toggle_maximize(id);
                        this.dismiss_menu();
                        cx.notify();
                    }
                }),
            );
        self.header_controls(head, tile, rect, cx)
            .child(self.tile_actions(tile, rect, viewport, cx))
    }
}
