use crate::{header::Header, Host, Pane, Rect, Tile};
use audio_toolkit_theme::{ui, THEME};
use gpui::{div, prelude::*, rgb, Context, IntoElement, MouseButton, Window};

pub(crate) fn frame<H: Host>(
    host: &H,
    tile: Tile<H::Pane>,
    rect: Rect,
    window: &Window,
    cx: &mut Context<H>,
) -> impl IntoElement {
    let pane = tile.pane;
    let active = Some(tile.id) == host.tiling().layout().focused;
    let frame = div()
        .id((pane.key(), tile.id.0))
        .when(
            host.tiling()
                .docking
                .as_ref()
                .is_some_and(|drag| drag.lifting(tile)),
            |s| s.opacity(THEME.opacity.lifted_tile),
        )
        .debug_selector(move || format!("pane-{}", pane.key()))
        .absolute()
        .left(ui(rect.x))
        .top(ui(rect.y))
        .w(ui(rect.w))
        .h(ui(rect.h))
        .rounded(ui(THEME.radius.panel))
        .bg(rgb(THEME.colors.panel))
        .overflow_hidden()
        .flex()
        .flex_col()
        .when(!pane.extend_under_header(), |s| {
            s.pt(ui(crate::TILE_HEADER_HEIGHT))
        })
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, window, cx| {
                if !window.default_prevented() {
                    window.focus(this.focus_handle(), cx);
                }
                this.tiling_mut().focus(tile.id);
                cx.notify()
            }),
        );
    let frame = host.body(frame, tile, rect, window, cx);
    frame.child(host.header(tile, rect, cx)).child(
        div()
            .absolute()
            .inset_0()
            .rounded(ui(THEME.radius.panel))
            .border_1()
            .border_color(rgb(if active {
                THEME.colors.focus()
            } else {
                THEME.colors.border
            })),
    )
}
