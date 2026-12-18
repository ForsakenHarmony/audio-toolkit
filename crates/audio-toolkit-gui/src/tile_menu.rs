//! One compact action menu for both the persistent header button and right-click.
use crate::{
    layout::{docking::Side, Pane, Rect, Tile},
    menu::Trigger,
    metrics::{GUTTER, TILE_HEADER_HEIGHT, TITLE_BAR_HEIGHT},
    AudioToolkitApp,
};
use audio_toolkit_ui::{theme::THEME, MenuItem, MenuSpec};
use gpui::{div, point, prelude::*, px, rgb, Context, Div, Pixels, Point, Window};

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

impl AudioToolkitApp {
    pub(crate) fn tile_actions(
        &self,
        tile: Tile,
        rect: Rect,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let open = self.menu_open(Trigger::Tile(tile.id));
        let anchor = point(
            px(GUTTER + rect.x + rect.w - WIDTH - 3.),
            px(TITLE_BAR_HEIGHT + rect.y + TILE_HEADER_HEIGHT),
        );
        let button = div()
            .id("tile-actions")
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
            .when(open, |s| s.bg(rgb(THEME.colors.selected())))
            .children((0..3).map(|_| {
                div().size(px(2.2)).rounded_full().bg(rgb(if open {
                    THEME.colors.accent
                } else {
                    THEME.colors.muted
                }))
            }));
        audio_toolkit_ui::menu_trigger(
            button,
            format!("{} tile actions", tile.pane.name()),
            open,
            move |this, keyboard, window, cx| {
                this.open_tile_menu(tile, anchor, keyboard, window, cx)
            },
            cx,
        )
    }

    pub(crate) fn open_tile_menu(
        &mut self,
        tile: Tile,
        position: Point<Pixels>,
        keyboard: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let layout = self.workspace.layout_mut();
        layout.focused = Some(tile.id);
        let (label, icon) = if layout.maximized.is_some() {
            ("Restore tile", RESTORE)
        } else {
            ("Maximize tile", EXPAND)
        };
        let items = vec![
            MenuItem::new(label, Action::Zoom).icon(icon),
            MenuItem::new("Duplicate to right", Action::Duplicate(Side::Right))
                .icon(RIGHT)
                .separator_before(),
            MenuItem::new("Duplicate below", Action::Duplicate(Side::Bottom)).icon(BELOW),
            MenuItem::new("Close tile", Action::Close)
                .icon(CLOSE)
                .separator_before(),
        ];
        let menu = MenuSpec {
            label: "Tile actions",
            position,
            width: WIDTH,
            items,
            highlighted: keyboard.then_some(0),
        };
        self.show_menu(
            Trigger::Tile(tile.id),
            menu,
            move |this, action, _| this.run_tile_action(tile, action),
            window,
            cx,
        );
    }

    pub(crate) fn open_picker(
        &mut self,
        tile: Tile,
        rect: Rect,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.workspace.layout_mut().focused = Some(tile.id);
        let anchor = point(
            px(GUTTER + rect.x + 19.),
            px(TITLE_BAR_HEIGHT + rect.y + TILE_HEADER_HEIGHT),
        );
        let items = Pane::ALL
            .map(|pane| MenuItem::new(pane.name(), pane).selector(format!("pick-{}", pane.key())));
        let selected = Pane::ALL.iter().position(|pane| *pane == tile.pane);
        let menu = MenuSpec {
            label: "Tile type",
            position: anchor,
            width: 150.,
            items: items.into(),
            highlighted: selected,
        };
        self.show_menu(
            Trigger::Picker(tile.id),
            menu,
            move |this, target, _| {
                if target != tile.pane {
                    this.workspace.remember();
                    this.workspace.layout_mut().change_view(tile.id, target);
                }
            },
            window,
            cx,
        );
    }

    fn run_tile_action(&mut self, tile: Tile, action: Action) {
        if !matches!(action, Action::Zoom) {
            self.workspace.remember();
        }
        let layout = self.workspace.layout_mut();
        match action {
            Action::Zoom => layout.toggle_maximize(tile.id),
            Action::Duplicate(side) => layout.duplicate(tile, side),
            Action::Close => layout.close(tile.id),
        }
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
