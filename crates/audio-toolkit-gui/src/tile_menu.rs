//! One compact action menu for both the persistent header button and right-click.
use crate::{
    layout::{docking::Side, Pane, Rect, Tile},
    metrics::{GUTTER, HEADER, TITLE_BAR_HEIGHT},
    AudioToolkitApp,
};
use audio_toolkit_ui::theme::THEME;
use gpui::{
    anchored, deferred, div, point, prelude::*, px, rgb, svg, Context, Div, MouseButton, Pixels,
    Point, Role, Window,
};

const WIDTH: f32 = 154.;
const EXPAND: &[u8] = include_bytes!("../assets/icons/maximize.svg");
const RESTORE: &[u8] = include_bytes!("../assets/icons/restore.svg");
const RIGHT: &[u8] = include_bytes!("../assets/icons/split-right.svg");
const BELOW: &[u8] = include_bytes!("../assets/icons/split-below.svg");
const CLOSE: &[u8] = include_bytes!("../assets/icons/close.svg");
#[derive(Clone, Copy)]
enum Action {
    Zoom,
    Duplicate(Side),
    Close,
}
const ACTIONS: [Action; 4] = [
    Action::Zoom,
    Action::Duplicate(Side::Right),
    Action::Duplicate(Side::Bottom),
    Action::Close,
];

pub(crate) struct TileMenu {
    tile: Tile,
    position: Point<Pixels>,
    maximized: bool,
    index: Option<usize>,
}

impl TileMenu {
    pub fn render(&self, cx: &mut Context<AudioToolkitApp>) -> impl IntoElement {
        let list = div()
            .id("tile-menu")
            .role(Role::Menu)
            .aria_label("Tile actions")
            .flex()
            .flex_col()
            .p(px(4.))
            .w(px(WIDTH))
            .rounded(px(THEME.radius.menu))
            .shadow_lg()
            .bg(rgb(THEME.chrome.menu))
            .border_1()
            .border_color(rgb(THEME.chrome.menu_border))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.tile_menu = None;
                cx.notify();
            }))
            .children(ACTIONS.into_iter().enumerate().map(|(index, action)| {
                let (label, icon) = match action {
                    Action::Zoom if self.maximized => ("Restore tile", RESTORE),
                    Action::Zoom => ("Maximize tile", EXPAND),
                    Action::Duplicate(Side::Right) => ("Duplicate to right", RIGHT),
                    Action::Duplicate(_) => ("Duplicate below", BELOW),
                    Action::Close => ("Close tile", CLOSE),
                };
                div()
                    .when(index == 1 || index == 3, |s| {
                        s.child(
                            div()
                                .my(px(3.))
                                .h(px(1.))
                                .bg(rgb(THEME.chrome.menu_separator)),
                        )
                    })
                    .child(
                        div()
                            .id(label)
                            .debug_selector(move || label.into())
                            .role(Role::MenuItem)
                            .aria_label(label)
                            .flex()
                            .items_center()
                            .h(px(22.))
                            .px(px(8.))
                            .gap(px(8.))
                            .rounded(px(THEME.radius.control))
                            .when(self.index == Some(index), |s| {
                                s.aria_active_descendant().bg(rgb(THEME.colors.selected()))
                            })
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(THEME.colors.hover)))
                            .child(
                                svg()
                                    .data(icon)
                                    .size(px(13.))
                                    .text_color(rgb(THEME.colors.muted)),
                            )
                            .child(label)
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.run_tile_action(action, cx)),
                            ),
                    )
            }));
        deferred(
            anchored()
                .position(self.position)
                .snap_to_window_with_margin(px(4.))
                .child(list),
        )
    }
}

impl AudioToolkitApp {
    pub(crate) fn tile_actions(
        &self,
        tile: Tile,
        rect: Rect,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let open = self
            .tile_menu
            .as_ref()
            .is_some_and(|m| m.tile.id == tile.id);
        let anchor = point(
            px(GUTTER + rect.x + rect.w - WIDTH - 3.),
            px(TITLE_BAR_HEIGHT + rect.y + HEADER),
        );
        div()
            .id("tile-actions")
            .role(Role::Button)
            .aria_label(format!("{} tile actions", tile.pane.name()))
            .aria_expanded(open)
            .debug_selector(move || format!("actions-{}", tile.pane.key()))
            .w(px(20.))
            .h(px(18.))
            .ml(px(2.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(2.))
            .rounded(px(THEME.radius.control))
            .focusable()
            .tab_stop(true)
            .focus_visible(|s| s.bg(rgb(THEME.colors.selected())))
            .cursor_pointer()
            .hover(|s| s.bg(rgb(THEME.colors.hover)))
            .when(open, |s| s.bg(rgb(THEME.colors.selected())))
            .children((0..3).map(|_| {
                div().size(px(2.2)).rounded_full().bg(rgb(if open {
                    THEME.colors.accent
                } else {
                    THEME.colors.muted
                }))
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    window.prevent_default();
                    if open {
                        this.tile_menu = None;
                        cx.notify();
                    } else {
                        this.open_tile_menu(tile, anchor, window, cx);
                    }
                }),
            )
            .on_click(
                cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                    if event.is_keyboard() {
                        this.open_tile_menu(tile, anchor, window, cx);
                    }
                }),
            )
            .on_key_down(
                cx.listener(move |this, event: &gpui::KeyDownEvent, window, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "down" | "space") {
                        this.open_tile_menu(tile, anchor, window, cx);
                        if let Some(menu) = &mut this.tile_menu {
                            menu.index = Some(0);
                        }
                        cx.stop_propagation();
                        window.prevent_default();
                    }
                }),
            )
    }

    pub(crate) fn open_tile_menu(
        &mut self,
        tile: Tile,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle, cx);
        self.clear_tile_interactions();
        let layout = self.workspace.layout_mut();
        layout.focused = Some(tile.id);
        self.tile_menu = Some(TileMenu {
            tile,
            position,
            maximized: layout.maximized.is_some(),
            index: None,
        });
        cx.notify();
    }

    pub(crate) fn tile_menu_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = &mut self.tile_menu else {
            return;
        };
        let count = ACTIONS.len();
        match key {
            "escape" | "tab" => self.tile_menu = None,
            "up" => menu.index = Some((menu.index.unwrap_or(0) + count - 1) % count),
            "down" => menu.index = Some((menu.index.unwrap_or(count - 1) + 1) % count),
            "home" => menu.index = Some(0),
            "end" => menu.index = Some(count - 1),
            "enter" | "space" => {
                let action = ACTIONS[menu.index.unwrap_or(0)];
                self.run_tile_action(action, cx);
            }
            _ => return,
        }
        window.prevent_default();
        cx.notify();
    }

    fn run_tile_action(&mut self, action: Action, cx: &mut Context<Self>) {
        let Some(menu) = self.tile_menu.take() else {
            return;
        };
        let tile = menu.tile;
        if !matches!(action, Action::Zoom) {
            self.workspace.remember();
        }
        let layout = self.workspace.layout_mut();
        match action {
            Action::Zoom => layout.toggle_maximize(tile.id),
            Action::Duplicate(side) => layout.duplicate(tile, side),
            Action::Close => layout.close(tile.id),
        }
        cx.notify();
    }

    pub(crate) fn empty_layout(&self, cx: &mut Context<Self>) -> Div {
        div()
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(4.))
            .child("Add a tile")
            .children(Pane::ALL.map(|pane| {
                div()
                    .id(pane.key())
                    .debug_selector(move || format!("add-{}", pane.key()))
                    .w(px(130.))
                    .py(px(4.))
                    .text_center()
                    .bg(rgb(THEME.colors.surface))
                    .rounded(px(THEME.radius.control))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(THEME.colors.hover)))
                    .child(pane.name())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.workspace.remember();
                        this.workspace.layout_mut().add(pane);
                        cx.notify();
                    }))
            }))
    }
}
