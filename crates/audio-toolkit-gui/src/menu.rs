use crate::{layout::TileId, AudioToolkitApp};
use audio_toolkit_ui::{MenuSpec, PopupMenu};
use gpui::{AnyView, AppContext, Context, Focusable, Window};

#[derive(PartialEq)]
pub(crate) enum Trigger {
    Tile(TileId),
    Picker(TileId),
    Trace,
}

pub(crate) struct OpenMenu {
    pub trigger: Trigger,
    pub view: AnyView,
}

impl AudioToolkitApp {
    pub(crate) fn menu_open(&self, trigger: Trigger) -> bool {
        self.menu
            .as_ref()
            .is_some_and(|menu| menu.trigger == trigger)
    }

    pub(crate) fn show_menu<A: Copy + 'static>(
        &mut self,
        trigger: Trigger,
        spec: MenuSpec<A>,
        run: impl Fn(&mut Self, A, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.clear_tile_interactions();
        let finish = cx.listener(move |this, choice: &Option<A>, window, cx| {
            this.menu = None;
            window.focus(&this.focus_handle, cx);
            if let Some(action) = *choice {
                run(this, action, cx);
            }
            cx.notify();
        });
        let view = cx.new(|cx| PopupMenu::new(spec, finish, cx));
        window.focus(&view.focus_handle(cx), cx);
        self.menu = Some(OpenMenu {
            trigger,
            view: view.into(),
        });
        cx.notify();
    }
}
