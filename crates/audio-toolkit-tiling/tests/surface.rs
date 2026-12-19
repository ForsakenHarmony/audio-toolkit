//! Exercise the public GPUI integration without depending on the audio workspace.
#![cfg(debug_assertions)]

use audio_toolkit_tiling::{
    surface, Axis, Host, Layout, MenuTrigger, Pane, Preset, Rect, Tile, TileId, Tiling, Viewport,
    GUTTER, TILE_HEADER_HEIGHT,
};
use audio_toolkit_ui::{MenuSpec, PopupMenu};
use gpui::{
    div, point, prelude::*, px, size, AnyView, Context, Div, FocusHandle, MouseButton, Pixels,
    Point, Stateful, TestAppContext, VisualTestContext, Window, WindowHandle,
};

const VIEWPORT: Viewport = Viewport {
    width: 800.,
    height: 500.,
    top: 80.,
    bottom: 5.,
};
const EDITOR: TileId = TileId(1);
const PREVIEW: TileId = TileId(2);

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Editor,
    Preview,
}

impl Pane for View {
    type Settings = u8;
    const ALL: &'static [Self] = &[Self::Editor, Self::Preview];
    fn extend_under_header(self) -> bool {
        self == Self::Preview
    }
    fn name(self) -> &'static str {
        self.key()
    }
    fn key(self) -> &'static str {
        match self {
            Self::Editor => "editor",
            Self::Preview => "preview",
        }
    }
}

struct Workspace {
    tiling: Tiling<View>,
    focus: FocusHandle,
    popup: Option<(MenuTrigger, AnyView)>,
}

impl Host for Workspace {
    type Pane = View;

    fn tiling(&self) -> &Tiling<View> {
        &self.tiling
    }
    fn tiling_mut(&mut self) -> &mut Tiling<View> {
        &mut self.tiling
    }
    fn focus_handle(&self) -> &FocusHandle {
        &self.focus
    }
    fn menu_open(&self, trigger: MenuTrigger) -> bool {
        self.popup
            .as_ref()
            .is_some_and(|(active, _)| *active == trigger)
    }
    fn dismiss_menu(&mut self) {
        self.popup = None;
    }
    fn show_menu<A: Copy + 'static>(
        &mut self,
        trigger: MenuTrigger,
        spec: MenuSpec<A>,
        run: impl Fn(&mut Self, A, &mut Context<Self>) + 'static,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        assert_eq!(
            spec.position,
            point(px(GUTTER + 19.), px(VIEWPORT.top + TILE_HEADER_HEIGHT))
        );
        let finish = cx.listener(move |this, choice: &Option<A>, _, cx| {
            this.dismiss_menu();
            if let Some(action) = *choice {
                run(this, action, cx);
            }
            cx.notify();
        });
        let popup = cx.new(|cx| PopupMenu::new(spec, finish, cx));
        self.popup = Some((trigger, popup.into()));
        cx.notify();
    }
    fn body(
        &self,
        frame: Stateful<Div>,
        tile: Tile<View>,
        _: Rect,
        _: &Window,
        _: &mut Context<Self>,
    ) -> Stateful<Div> {
        frame.child(
            div()
                .flex_1()
                .debug_selector(move || format!("body-{}", tile.pane.key())),
        )
    }
    fn header_controls(&self, head: Div, _: Tile<View>, _: Rect, _: &mut Context<Self>) -> Div {
        head.child(div().flex_1())
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(div().h(px(VIEWPORT.top)))
            .child(
                surface(self, VIEWPORT, |_| div(), window, cx)
                    .when_some(self.popup.as_ref(), |s, (_, popup)| s.child(popup.clone())),
            )
            .child(div().h(px(VIEWPORT.bottom)))
    }
}

fn setup() -> (TestAppContext, WindowHandle<Workspace>, VisualTestContext) {
    let mut cx = TestAppContext::single();
    let window = cx.open_window(size(px(VIEWPORT.width), px(VIEWPORT.height)), |_, cx| {
        let split = Preset::split(
            "columns",
            Axis::X,
            [80., 80.],
            |_, rect| rect.w / 2.,
            [
                Preset::leaf(EDITOR, View::Editor),
                Preset::leaf(PREVIEW, View::Preview),
            ],
        );
        Workspace {
            tiling: Tiling::new(Layout::new(split, EDITOR)),
            focus: cx.focus_handle(),
            popup: None,
        }
    });
    let ui = VisualTestContext::from_window(window.into(), &cx);
    (cx, window, ui)
}

fn drag_to_top(ui: &mut VisualTestContext) -> Point<Pixels> {
    let grip = ui.debug_bounds("grip-editor").unwrap().center();
    ui.simulate_mouse_down(grip, MouseButton::Left, Default::default());
    ui.simulate_mouse_move(
        grip + point(px(10.), px(0.)),
        MouseButton::Left,
        Default::default(),
    );
    let top = ui.debug_bounds("dock-Outer(Top)").unwrap().center();
    assert_eq!(top.y, px(VIEWPORT.top + 9.));
    ui.simulate_mouse_move(top, MouseButton::Left, Default::default());
    top
}

#[test]
fn docking_and_picker_use_the_hosts_window_offsets() {
    let (cx, window, mut ui) = setup();
    let top = drag_to_top(&mut ui);
    ui.simulate_mouse_up(top, MouseButton::Left, Default::default());
    let editor = ui.debug_bounds("pane-editor").unwrap();
    assert_eq!(editor.size.width, px(VIEWPORT.bounds().w));
    assert_eq!(
        ui.debug_bounds("pane-preview").unwrap().bottom(),
        px(VIEWPORT.height - VIEWPORT.bottom)
    );
    for selector in ["name-editor", "pick-preview"] {
        let position = ui.debug_bounds(selector).unwrap().center();
        ui.simulate_click(position, Default::default());
    }
    cx.read(|cx| {
        assert!(
            window
                .read(cx)
                .unwrap()
                .tiling
                .layout()
                .tile(EDITOR)
                .unwrap()
                .pane
                == View::Preview
        )
    });
}

#[test]
fn dropping_after_an_edit_cannot_revert_the_edit() {
    let (mut cx, window, mut ui) = setup();
    for close in [false, true] {
        let top = drag_to_top(&mut ui);
        window
            .update(&mut cx, |this, _, cx| {
                this.tiling.edit_settings(EDITOR, |_| {});
                assert!(this.tiling.docking());
                if close {
                    this.tiling.edit_layout(|layout| layout.close(PREVIEW));
                } else {
                    this.tiling.edit_settings(EDITOR, |value| *value = 42);
                }
                assert!(!this.tiling.docking());
                cx.notify();
            })
            .unwrap();
        ui.simulate_mouse_up(top, MouseButton::Left, Default::default());
        cx.read(|cx| {
            let layout = window.read(cx).unwrap().tiling.layout();
            assert_eq!(layout.tile(EDITOR).unwrap().settings, 42);
            assert_eq!(layout.tile(PREVIEW).is_none(), close);
        });
    }
}

#[test]
fn dragging_against_a_divider_limit_does_not_spend_undo_steps() {
    let (mut cx, window, mut ui) = setup();
    let divider = |ui: &mut VisualTestContext| ui.debug_bounds("divider-columns").unwrap().center();
    let original = divider(&mut ui);
    for _ in 0..3 {
        let start = divider(&mut ui);
        let end = point(px(5.), start.y);
        ui.simulate_mouse_down(start, MouseButton::Left, Default::default());
        ui.simulate_mouse_move(end, MouseButton::Left, Default::default());
        ui.simulate_mouse_up(end, MouseButton::Left, Default::default());
        assert_eq!(ui.debug_bounds("pane-editor").unwrap().size.width, px(80.));
    }
    window
        .update(&mut cx, |this, _, cx| {
            this.tiling.undo();
            assert!(!this.tiling.can_undo());
            cx.notify();
        })
        .unwrap();
    cx.run_until_parked();
    assert_eq!(divider(&mut ui), original);
}

#[test]
fn editor_reserves_header_space_and_preview_extends_under_it() {
    let (_cx, _window, mut ui) = setup();
    for (pane, content, inset) in [
        ("pane-editor", "body-editor", TILE_HEADER_HEIGHT),
        ("pane-preview", "body-preview", 0.),
    ] {
        let frame = ui.debug_bounds(pane).unwrap();
        let body = ui.debug_bounds(content).unwrap();
        assert_eq!(body.top(), frame.top() + px(inset));
        assert_eq!(body.bottom(), frame.bottom());
    }
}
