use crate::tooltip;
use audio_toolkit_theme::THEME;
use gpui::{
    anchored, deferred, div, point, prelude::*, px, rgb, AnyElement, App, SharedString, Window,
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
