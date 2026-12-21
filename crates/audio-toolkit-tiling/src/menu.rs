use crate::{Host, MenuTrigger};
use audio_toolkit_ui::{MenuSpec, PopupMenu};
use gpui::{AnyView, AppContext, Context, Focusable, Window};

pub struct OpenMenu {
    pub trigger: Option<MenuTrigger>,
    pub view: AnyView,
}

impl OpenMenu {
    pub fn new<H: Host, A: Copy + 'static>(
        trigger: Option<MenuTrigger>,
        spec: MenuSpec<A>,
        run: impl Fn(&mut H, A, &mut Context<H>) + 'static,
        window: &mut Window,
        cx: &mut Context<H>,
    ) -> Self {
        let finish = cx.listener(move |this, choice: &Option<A>, window, cx| {
            this.dismiss_menu();
            window.focus(this.focus_handle(), cx);
            if let Some(action) = *choice {
                run(this, action, cx);
            }
            cx.notify();
        });
        let view = cx.new(|cx| PopupMenu::new(spec, finish, cx));
        window.focus(&view.focus_handle(cx), cx);
        cx.notify();
        Self {
            trigger,
            view: view.into(),
        }
    }
}
