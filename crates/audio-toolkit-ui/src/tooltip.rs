use audio_toolkit_theme::{root_style, THEME};
use gpui::{div, prelude::*, px, rgb, Context, SharedString, Window};

/// Shared tooltip presentation for controls that already own an accessible role.
pub fn tooltip(
    id: &'static str,
    description: impl Into<SharedString>,
) -> impl Fn(&mut Window, &mut gpui::App) -> gpui::AnyView {
    let description = description.into();
    move |_, cx| {
        cx.new(|_| Tooltip {
            id,
            description: description.clone(),
        })
        .into()
    }
}

struct Tooltip {
    id: &'static str,
    description: SharedString,
}

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let id = self.id;
        root_style(div())
            .debug_selector(move || format!("{id}-details"))
            .bg(rgb(THEME.colors.raised))
            .border_1()
            .border_color(rgb(THEME.colors.strong_border))
            .rounded(px(THEME.radius.menu))
            .px(px(8.))
            .py(px(5.))
            .w(px(230.))
            .whitespace_normal()
            .child(self.description.clone())
    }
}
