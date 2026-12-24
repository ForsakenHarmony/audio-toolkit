use crate::{comparison::Comparison, AudioToolkitApp};
use audio_toolkit_ui::{MenuItem, MenuSpec};
use gpui::{Context, Pixels, Point, Window};

type Action = fn(&mut Comparison, usize);

impl AudioToolkitApp {
    pub(super) fn open_trace_menu(
        &mut self,
        id: usize,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let data = &self.comparison;
        let visible = data.visible().any(|i| i == id);
        let mut items: Vec<MenuItem<Action>> =
            vec![MenuItem::new("Set as A", |c, id| c.choose(id, false))];
        if id != data.a() || data.b().is_some() {
            items.push(MenuItem::new("Set as B", |c, id| c.choose(id, true)));
        }
        items.push(MenuItem::new("Solo trace", |c, id| {
            c.choose(id, false);
            c.solo();
        }));
        if !visible || data.b().is_some() {
            items.push(MenuItem::new(
                if visible { "Hide trace" } else { "Show trace" },
                Comparison::toggle,
            ));
        }
        let menu = MenuSpec {
            label: "Trace actions",
            width: 144.,
            items,
            highlighted: Some(0),
        };
        self.clear_tile_interactions();
        self.menu = Some(audio_toolkit_tiling::OpenMenu::new(
            audio_toolkit_tiling::MenuTrigger::Context(position),
            menu,
            move |this, run, cx| {
                this.edit(cx, |c| run(c, id));
            },
            window,
            cx,
        ));
    }
}
