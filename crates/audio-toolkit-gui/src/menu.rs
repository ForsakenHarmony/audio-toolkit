use crate::AudioToolkitApp;
use audio_toolkit_tiling::MenuTrigger;
use audio_toolkit_ui::{MenuSpec, PopupMenu};
use gpui::{AnyView, AppContext, Context, Focusable, Window};

pub(crate) struct OpenMenu {
    pub trigger: Option<MenuTrigger>,
    pub view: AnyView,
}

impl AudioToolkitApp {
    pub(crate) fn show_popup<A: Copy + 'static>(
        &mut self,
        trigger: Option<MenuTrigger>,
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
