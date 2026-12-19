use audio_toolkit_ui::theme::{with_alpha, THEME};
use gpui::{
    div, prelude::*, px, rgb, App, IntoElement, Pixels, RenderOnce, Window, WindowControlArea,
};

#[derive(IntoElement)]
pub struct WindowsWindowControls {
    button_height: Pixels,
}

impl WindowsWindowControls {
    pub fn new(button_height: Pixels) -> Self {
        Self { button_height }
    }
}

impl RenderOnce for WindowsWindowControls {
    fn render(self, window: &mut Window, _cx: &mut App) -> impl IntoElement {
        div()
            .id("windows-window-controls")
            // The caption glyphs are shared by Windows 10 and 11.
            .font_family("Segoe MDL2 Assets")
            .flex()
            .flex_row()
            .content_stretch()
            .max_h(self.button_height)
            .min_h(self.button_height)
            .child(WindowsCaptionButton::Minimize)
            .child(if window.is_maximized() {
                WindowsCaptionButton::Restore
            } else {
                WindowsCaptionButton::Maximize
            })
            .child(WindowsCaptionButton::Close)
    }
}

#[derive(IntoElement)]
enum WindowsCaptionButton {
    Minimize,
    Restore,
    Maximize,
    Close,
}

impl WindowsCaptionButton {
    fn id(&self) -> &'static str {
        match self {
            Self::Minimize => "windows-minimize",
            Self::Restore => "windows-restore",
            Self::Maximize => "windows-maximize",
            Self::Close => "windows-close",
        }
    }

    fn icon(&self) -> &'static str {
        match self {
            Self::Minimize => "\u{e921}",
            Self::Restore => "\u{e923}",
            Self::Maximize => "\u{e922}",
            Self::Close => "\u{e8bb}",
        }
    }

    fn control_area(&self) -> WindowControlArea {
        match self {
            Self::Close => WindowControlArea::Close,
            Self::Restore | Self::Maximize => WindowControlArea::Max,
            Self::Minimize => WindowControlArea::Min,
        }
    }
}

impl RenderOnce for WindowsCaptionButton {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let (hover_bg, hover_fg, active_bg, active_fg) = match self {
            Self::Close => (
                rgb(THEME.colors.window_close),
                rgb(THEME.colors.bright),
                with_alpha(
                    THEME.colors.window_close,
                    THEME.opacity.caption_close_pressed,
                ),
                with_alpha(THEME.colors.emphasis, THEME.opacity.caption_close_pressed),
            ),
            _ => (
                with_alpha(THEME.colors.emphasis, THEME.opacity.caption_hover),
                rgb(THEME.colors.text),
                with_alpha(THEME.colors.emphasis, THEME.opacity.caption_pressed),
                rgb(THEME.colors.text),
            ),
        };

        div()
            .id(self.id())
            .occlude()
            .flex()
            .justify_center()
            .items_center()
            .w(px(36.0))
            .h_full()
            .text_size(px(THEME.font.small))
            .text_color(rgb(THEME.colors.text))
            .hover(|style| style.bg(hover_bg).text_color(hover_fg))
            .active(|style| style.bg(active_bg).text_color(active_fg))
            .window_control_area(self.control_area())
            .child(self.icon())
    }
}
