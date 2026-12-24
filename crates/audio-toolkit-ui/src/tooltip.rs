use audio_toolkit_theme::{root_style, ui, THEME};
use gpui::{div, prelude::*, rgb, Context, SharedString, Window};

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
            .rounded(ui(THEME.radius.menu))
            .px(ui(8.))
            .py(ui(5.))
            .w(ui(230.))
            .whitespace_normal()
            .child(self.description.clone())
    }
}
