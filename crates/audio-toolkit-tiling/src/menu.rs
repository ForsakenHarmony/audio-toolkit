use crate::{Host, MenuTrigger};
use audio_toolkit_ui::{MenuSpec, PopupMenu};
use gpui::{AnyView, AppContext, Context, Focusable, Window};

pub struct OpenMenu {
    pub(crate) trigger: MenuTrigger,
    pub(crate) view: AnyView,
}

impl OpenMenu {
    pub fn new<H: Host, A: Copy + 'static>(
        trigger: MenuTrigger,
        spec: MenuSpec<A>,
        run: impl Fn(&mut H, A, &mut Context<H>) + 'static,
        window: &mut Window,
        cx: &mut Context<H>,
    ) -> Self {
        Self::with_window(
            trigger,
            spec,
            move |this: &mut H, choice, _, cx| {
                if let Some(action) = choice {
                    run(this, action, cx);
                }
            },
            window,
            cx,
        )
    }

    /// The caller can restore focus or open the next menu while handling dismissal.
    pub fn with_window<H: Host, A: Copy + 'static>(
        trigger: MenuTrigger,
        spec: MenuSpec<A>,
        run: impl Fn(&mut H, Option<A>, &mut Window, &mut Context<H>) + 'static,
        window: &mut Window,
        cx: &mut Context<H>,
    ) -> Self {
        let finish = cx.listener(move |this, choice: &Option<A>, window, cx| {
            this.dismiss_menu();
            window.focus(this.focus_handle(), cx);
            run(this, *choice, window, cx);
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
