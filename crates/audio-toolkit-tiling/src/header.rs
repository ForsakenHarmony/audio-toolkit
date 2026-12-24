use crate::{
    tile_menu::{MenuTrigger, TileMenu},
    Host, Pane, Rect, Tile, TILE_HEADER_HEIGHT,
};
use audio_toolkit_theme::{ui, THEME};
use audio_toolkit_ui::menu_chevron;
use gpui::{div, prelude::*, rgb, Context, Div};

pub const COMPACT_WIDTH: f32 = 180.;

pub fn row() -> Div {
    div().flex().items_center().h(ui(18.)).whitespace_nowrap()
}

pub fn badge(label: impl IntoElement) -> Div {
    div()
        .flex_1()
        .text_right()
        .pr(ui(6.))
        .text_color(rgb(THEME.colors.muted))
        .min_w_0()
        .truncate()
        .child(label)
}

pub fn setting(value: &'static str) -> Div {
    compact_setting(value).px(ui(3.))
}

pub fn compact_setting(value: &'static str) -> Div {
    audio_toolkit_ui::dropdown_label(value)
}

fn grip() -> Div {
    div()
        .flex()
        .flex_col()
        .gap(ui(2.))
        .children((0..3).map(|_| {
            div().flex().gap(ui(2.)).children((0..2).map(|_| {
                div()
                    .size(ui(2.))
                    .rounded_full()
                    .bg(rgb(THEME.colors.faint))
            }))
        }))
}

impl<H: Host> Header for H {}
pub(crate) trait Header: Host {
    fn header(&self, tile: Tile<Self::Pane>, rect: Rect, cx: &mut Context<Self>) -> Div {
        let pane = tile.pane;
        let id = tile.id;
        let active = self.tiling().layout().focused == Some(id);
        let max = self.tiling().layout().maximized.is_some();
        let grip = row()
            .id(("grip", id.0))
            .debug_selector(move || format!("grip-{}", pane.key()))
            .w(ui(16.))
            .flex_none()
            .justify_center()
            .child(grip())
            .when(!max, |s| {
                s.cursor_grab().on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(move |this, e: &gpui::MouseDownEvent, window, cx| {
                        if e.click_count == 1 {
                            this.tiling_mut().begin_dock(
                                tile,
                                e.position / audio_toolkit_theme::interface_scale(window),
                            );
                            cx.notify();
                        }
                    }),
                )
            });
        let picking = self
            .menu()
            .is_some_and(|m| matches!(m.trigger, MenuTrigger::Picker(tile) if tile == id));
        let name = row()
            .id(("name", id.0))
            .debug_selector(move || format!("name-{}", pane.key()))
            .h_full()
            .gap(ui(5.))
            .pl(ui(2.))
            .pr(ui(6.))
            .min_w(ui(pane.title_min_width(rect.w)))
            .rounded(ui(THEME.radius.control))
            .child(div().min_w_0().truncate().child(pane.name()))
            .child(menu_chevron(active));
        let name = audio_toolkit_ui::menu_trigger(
            name,
            format!("{} tile type", pane.name()),
            picking,
            move |this, _, window, cx| this.open_picker(tile, window, cx),
            cx,
        );
        let head = row()
            .absolute()
            .top_0()
            .left_0()
            .w_full()
            .h(ui(TILE_HEADER_HEIGHT))
            .occlude()
            .px(ui(3.))
            .child(grip)
            .child(name)
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(move |this, e: &gpui::MouseDownEvent, window, cx| {
                    window.prevent_default();
                    this.open_tile_menu(tile, Some(e.position), false, window, cx);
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
            .child(self.tile_actions(tile, cx))
    }
}
