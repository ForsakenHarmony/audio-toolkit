use audio_toolkit_theme::{root_style, THEME};
use gpui::{div, prelude::*, px, rgb, Context, SharedString, Window};

/// Show the same explanation on hover and to assistive technology.
pub fn tooltip_label(
    id: &'static str,
    label: impl IntoElement,
    description: impl Into<SharedString>,
) -> impl IntoElement {
    let description = description.into();
    div()
        .id(id)
        .debug_selector(move || id.into())
        .role(gpui::Role::Label)
        .aria_description(description.clone())
        .child(label)
        .tooltip(tooltip(id, description))
}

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
            .child(self.description.clone())
    }
}
