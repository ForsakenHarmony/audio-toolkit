//! One compact action menu for both the persistent header button and right-click.
use crate::{docking::Side, Host, Pane, Rect, Tile, TileId, Viewport, GUTTER, TILE_HEADER_HEIGHT};
use audio_toolkit_theme::{ui, THEME};
use audio_toolkit_ui::{MenuItem, MenuSpec};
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

impl<H: Host> TileMenu for H {}
pub(crate) trait TileMenu: Host {
    fn tile_actions(&self, tile: Tile<Self::Pane>, cx: &mut Context<Self>) -> impl IntoElement {
        let open = self
            .menu()
            .is_some_and(|menu| matches!(menu.trigger, MenuTrigger::Tile(id, _) if id == tile.id));
        let button = div()
            .id("tile-actions")
            .debug_selector(move || format!("actions-{}", tile.pane.key()))
            .w(ui(20.))
            .h(ui(18.))
            .ml(ui(2.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .gap(ui(2.))
            .rounded(ui(THEME.radius.control))
            .when(open, |s| s.bg(rgb(THEME.colors.selected())))
            .children((0..3).map(|_| {
                div().size(ui(2.2)).rounded_full().bg(rgb(if open {
                    THEME.colors.accent
                } else {
                    THEME.colors.muted
                }))
            }));
        audio_toolkit_ui::menu_trigger(
            button,
            format!("{} tile actions", tile.pane.name()),
            open,
            move |this, keyboard, window, cx| this.open_tile_menu(tile, None, keyboard, window, cx),
            cx,
        )
    }

    fn open_tile_menu(
        &mut self,
        tile: Tile<Self::Pane>,
        position: Option<Point<Pixels>>,
        keyboard: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tiling_mut().focus(tile.id);
        let layout = self.tiling().layout();
        let mut items = Vec::new();
        let mut duplicate =
            MenuItem::new("Duplicate to right", Action::Duplicate(Side::Right)).icon(RIGHT);
        if layout.has_multiple_tiles() {
            let (label, icon) = if layout.maximized().is_some() {
                ("Restore tile", RESTORE)
            } else {
                ("Maximize tile", EXPAND)
            };
            items.push(MenuItem::new(label, Action::Zoom).icon(icon));
            duplicate = duplicate.separator_before();
        }
        items.push(duplicate);
        items.push(MenuItem::new("Duplicate below", Action::Duplicate(Side::Bottom)).icon(BELOW));
        items.push(
            MenuItem::new("Close tile", Action::Close)
                .icon(CLOSE)
                .separator_before(),
        );
        let menu = MenuSpec {
            label: "Tile actions",
            width: WIDTH,
            items,
            highlighted: keyboard.then_some(0),
        };
        self.show_menu(
            MenuTrigger::Tile(tile.id, position),
            menu,
            move |this, action, _| {
                let tiling = this.tiling_mut();
                match action {
                    Action::Zoom => tiling.layout.toggle_maximize(tile.id),
                    Action::Duplicate(side) => {
                        tiling.edit_layout(|layout| layout.duplicate(tile.id, side))
                    }
                    Action::Close => tiling.edit_layout(|layout| layout.close(tile.id)),
                }
            },
            window,
            cx,
        );
    }

    fn open_picker(&mut self, tile: Tile<Self::Pane>, window: &mut Window, cx: &mut Context<Self>) {
        self.tiling_mut().focus(tile.id);
        let items = Self::Pane::ALL
            .iter()
            .copied()
            .map(|pane| MenuItem::new(pane.name(), pane).selector(format!("pick-{}", pane.key())));
        let selected = Self::Pane::ALL.iter().position(|pane| *pane == tile.pane);
        let menu = MenuSpec {
            label: "Tile type",
            width: 150.,
            items: items.collect(),
            highlighted: selected,
        };
        self.show_menu(
            MenuTrigger::Picker(tile.id),
            menu,
            move |this, target, _| {
                if target != tile.pane {
                    this.tiling_mut()
                        .edit_layout(|layout| layout.change_view(tile.id, target));
                }
            },
            window,
            cx,
        );
    }

    fn empty_layout(&self, cx: &mut Context<Self>) -> Div {
        div()
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(ui(4.))
            .child("Add a tile")
            .children(Self::Pane::ALL.iter().copied().map(|pane| {
                div()
                    .id(pane.key())
                    .debug_selector(move || format!("add-{}", pane.key()))
                    .w(ui(130.))
                    .py(ui(4.))
                    .text_center()
                    .bg(rgb(THEME.colors.surface))
                    .rounded(ui(THEME.radius.control))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(THEME.colors.hover)))
                    .child(pane.name())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.tiling_mut()
                            .edit_layout(|layout| layout.add_to_empty(pane));
                        cx.notify();
                    }))
            }))
    }
}

#[derive(Clone, Copy)]
pub enum MenuTrigger {
    Tile(TileId, Option<Point<Pixels>>),
    Picker(TileId),
    Context(Point<Pixels>),
}

impl MenuTrigger {
    pub(crate) fn position<P: Pane>(
        self,
        panes: &[(Tile<P>, Rect)],
        viewport: Viewport,
        scale: f32,
    ) -> Option<Point<Pixels>> {
        // Right-click menus stay at the pointer. Header buttons follow their tile.
        let id = match self {
            Self::Tile(_, Some(position)) | Self::Context(position) => return Some(position),
            Self::Tile(id, None) | Self::Picker(id) => id,
        };
        let (_, rect) = panes.iter().find(|(tile, _)| tile.id == id)?;
        let offset = if matches!(self, Self::Picker(_)) {
            19.
        } else {
            rect.w - WIDTH - 3.
        };
        Some(
            point(
                px(GUTTER + rect.x + offset),
                px(viewport.top + rect.y + TILE_HEADER_HEIGHT),
            ) * scale,
        )
    }
}
