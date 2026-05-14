use gpui::{
    div, prelude::*, px, relative, rgb, rgba, App, IntoElement, Pixels, RenderOnce, SharedString,
    Window, WindowControlArea,
};

use crate::theme;

#[derive(IntoElement)]
pub struct WindowsWindowControls {
    button_height: Pixels,
}

impl WindowsWindowControls {
    pub fn new(button_height: Pixels) -> Self {
        Self { button_height }
    }

    #[cfg(not(target_os = "windows"))]
    fn font_family() -> &'static str {
        "Segoe Fluent Icons"
    }

    #[cfg(target_os = "windows")]
    fn font_family() -> &'static str {
        use windows::Wdk::System::SystemServices::RtlGetVersion;

        let mut version = unsafe { std::mem::zeroed() };
        let status = unsafe { RtlGetVersion(&mut version) };

        if status.is_ok() && version.dwBuildNumber >= 22000 {
            "Segoe Fluent Icons"
        } else {
            "Segoe MDL2 Assets"
        }
    }
}

impl RenderOnce for WindowsWindowControls {
    fn render(self, window: &mut Window, _cx: &mut App) -> impl IntoElement {
        div()
            .id("windows-window-controls")
            .font_family(Self::font_family())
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
                rgba(0xe81120ff),
                rgb(theme::TEXT_WHITE),
                rgba(0xe81120cc),
                rgba(0xffffffcc),
            ),
            _ => (
                rgba(0xffffff14),
                rgb(theme::TEXT_PRIMARY),
                rgba(0xffffff0f),
                rgb(theme::TEXT_PRIMARY),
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
            .text_size(px(10.0))
            .text_color(rgb(theme::TEXT_PRIMARY))
            .hover(|style| style.bg(hover_bg).text_color(hover_fg))
            .active(|style| style.bg(active_bg).text_color(active_fg))
            .window_control_area(self.control_area())
            .child(self.icon())
    }
}

#[derive(IntoElement)]
pub struct WorkspaceTab {
    label: SharedString,
    active: bool,
}

impl WorkspaceTab {
    pub fn new(label: impl Into<SharedString>, active: bool) -> Self {
        Self {
            label: label.into(),
            active,
        }
    }
}

impl RenderOnce for WorkspaceTab {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let foreground = if self.active {
            theme::TAB_ACTIVE_TEXT
        } else {
            theme::TAB_INACTIVE_TEXT
        };

        div()
            .flex()
            .items_center()
            .justify_center()
            .text_color(rgb(foreground))
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(px(24.0))
                    .px_2()
                    .text_xs()
                    .line_height(relative(1.))
                    .child(self.label),
            )
    }
}

#[derive(IntoElement)]
pub struct PanelDropdown {
    label: SharedString,
}

impl PanelDropdown {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
        }
    }
}

impl RenderOnce for PanelDropdown {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap_1()
            .h(px(theme::DROPDOWN_HEIGHT))
            .px_1()
            .rounded(px(theme::CONTROL_RADIUS))
            .border_1()
            .border_color(rgba(theme::CONTROL_BORDER_ALPHA))
            .bg(rgb(theme::PANEL_DROPDOWN_BACKGROUND))
            .text_color(rgb(theme::TEXT_WHITE))
            .child(
                div()
                    .flex()
                    .items_center()
                    .h_full()
                    .min_w_0()
                    .text_xs()
                    .line_height(relative(1.))
                    .truncate()
                    .child(self.label),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .h_full()
                    .text_xs()
                    .line_height(relative(1.))
                    .text_color(rgb(theme::TEXT_WHITE))
                    .child("v"),
            )
    }
}

#[derive(IntoElement)]
pub struct PanelFrame {
    title: SharedString,
}

impl PanelFrame {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
        }
    }
}

impl RenderOnce for PanelFrame {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        div()
            .flex_1()
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(px(theme::PANEL_RADIUS))
            .border_1()
            .border_color(rgba(theme::PANEL_BORDER_ALPHA))
            .bg(rgb(theme::PANEL_BACKGROUND))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(theme::PANEL_HEADER_HEIGHT))
                    .px_2()
                    .bg(rgb(theme::PANEL_BAR_BACKGROUND))
                    .child(PanelDropdown::new(self.title))
                    .child(div().w(px(1.0))),
            )
            .child(div().flex_1().bg(rgb(theme::WINDOW_SURFACE)))
    }
}
