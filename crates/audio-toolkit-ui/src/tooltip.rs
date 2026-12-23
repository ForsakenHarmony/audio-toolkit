use audio_toolkit_theme::{root_style, THEME};
use gpui::{div, prelude::*, px, rgb, Context, Window};

/// Show the same explanation on hover and to assistive technology.
pub fn tooltip_label(
    id: &'static str,
    label: impl IntoElement,
    description: &'static str,
) -> impl IntoElement {
    div()
        .id(id)
        .debug_selector(move || id.into())
        .role(gpui::Role::Label)
        .aria_description(description)
        .child(label)
        .tooltip(tooltip(id, description))
}

/// Shared tooltip presentation for controls that already own an accessible role.
pub fn tooltip(
    id: &'static str,
    description: &'static str,
) -> impl Fn(&mut Window, &mut gpui::App) -> gpui::AnyView {
    move |_, cx| cx.new(|_| Tooltip { id, description }).into()
}

struct Tooltip {
    id: &'static str,
    description: &'static str,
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
            .child(self.description)
    }
}
