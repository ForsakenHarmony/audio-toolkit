use audio_toolkit_theme::{root_style, THEME};
use gpui::{
    anchored, deferred, div, point, prelude::*, px, rgb, AnyElement, App, Context, SharedString,
    Window,
};

/// Show the same explanation on hover and to assistive technology.
pub fn tooltip_label(
    id: &'static str,
    label: impl IntoElement,
    description: impl Into<SharedString>,
) -> TooltipLabel {
    TooltipLabel {
        id,
        label: label.into_any_element(),
        description: description.into(),
        focusable: false,
    }
}

#[derive(IntoElement)]
pub struct TooltipLabel {
    id: &'static str,
    label: AnyElement,
    description: SharedString,
    focusable: bool,
}

impl TooltipLabel {
    /// Allow a standalone label to reveal its description on keyboard focus.
    pub fn focusable(mut self) -> Self {
        self.focusable = true;
        self
    }
}

impl RenderOnce for TooltipLabel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id;
        let label = div()
            .id(id)
            .debug_selector(move || id.into())
            .role(gpui::Role::Label)
            .aria_description(self.description.clone())
            .child(self.label);
        let details = tooltip(id, self.description);
        if !self.focusable {
            return label.tooltip(details);
        }

        let state = window.use_keyed_state(id, cx, |_, cx| cx.focus_handle().tab_stop(true));
        let handle = state.read(cx);
        let label = label
            .track_focus(handle)
            .focus_visible(|s| s.bg(rgb(THEME.colors.selected())));
        if handle.is_focused(window) && window.last_input_was_keyboard() {
            label.child(deferred(
                anchored()
                    .offset(point(px(0.), px(3.)))
                    .snap_to_window_with_margin(px(3.))
                    .child(details(window, cx)),
            ))
        } else {
            label.tooltip(details)
        }
    }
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
            .whitespace_normal()
            .child(self.description.clone())
    }
}
