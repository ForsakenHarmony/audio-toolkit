use crate::row;
use audio_toolkit_theme::{ui, THEME};
use gpui::{div, prelude::*, px, rgb, Div};

/// Shared spacing for a column of grouped fields.
pub struct Form {
    padding: f32,
    pub gap: f32,
    heading: f32,
}

impl Form {
    pub const COMPACT_HEIGHT: f32 = 690.;

    pub fn for_window(window: &gpui::Window) -> Self {
        Self::new(
            window.viewport_size().height
                <= px(Self::COMPACT_HEIGHT) * audio_toolkit_theme::interface_scale(window),
        )
    }

    pub fn new(compact: bool) -> Self {
        if compact {
            Self {
                padding: 3.,
                gap: 2.,
                heading: 20.,
            }
        } else {
            Self {
                padding: 5.,
                gap: 3.,
                heading: 22.,
            }
        }
    }

    pub fn heading(&self, label: impl IntoElement) -> Div {
        row()
            .h(ui(self.heading))
            .px(ui(1.))
            .justify_between()
            .font_weight(THEME.font.bold)
            .child(label)
    }

    pub fn group(&self) -> Div {
        div()
            .flex()
            .flex_col()
            .flex_none()
            .px(ui(7.))
            .py(ui(self.padding))
            .rounded(ui(THEME.radius.group))
            .bg(rgb(THEME.colors.surface))
    }
}

pub fn form_body() -> Div {
    div()
        .flex()
        .flex_col()
        .size_full()
        .px(ui(7.))
        .pt(ui(3.))
        .pb(ui(4.))
        .text_color(rgb(THEME.colors.text))
        .whitespace_nowrap()
}
