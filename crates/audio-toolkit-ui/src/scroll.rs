//! Vertical tile scrolling. The thumb overlays the edge without changing layout.
use audio_toolkit_theme::interface_scale;
use audio_toolkit_theme::THEME;
use gpui::{div, prelude::*, px, rgb, App, Div, Element, ScrollHandle, Stateful, Window};
use gpui_base::{Scrollbar, ScrollbarMode};

pub fn scrollable(content: Stateful<Div>) -> Stateful<Div> {
    scroll_container(content, ScrollMode::Plain)
}

/// Reveal focused fields and keep the editor active during scrollbar drags.
pub fn scrollable_form_body(content: Stateful<Div>) -> Stateful<Div> {
    scroll_container(content, ScrollMode::Form)
}

pub fn tracked_scrollable(content: Stateful<Div>, handle: &ScrollHandle) -> Stateful<Div> {
    scroll_container(content, ScrollMode::Tracked(handle.clone()))
}

enum ScrollMode {
    Plain,
    Form,
    Tracked(ScrollHandle),
}

fn scroll_container(content: Stateful<Div>, mode: ScrollMode) -> Stateful<Div> {
    // Scope the handle to this copy of the tile and the content it displays.
    div()
        .id(Element::id(&content).expect("scrollable content has an id"))
        .size_full()
        .flex_1()
        .min_h_0()
        .child(ScrollBody { content, mode })
}

#[derive(IntoElement)]
struct ScrollBody {
    content: Stateful<Div>,
    mode: ScrollMode,
}

impl RenderOnce for ScrollBody {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let form = matches!(self.mode, ScrollMode::Form);
        let handle = match self.mode {
            ScrollMode::Tracked(handle) => handle,
            ScrollMode::Plain | ScrollMode::Form => window
                .use_state(cx, |_, _| ScrollHandle::new())
                .read(cx)
                .clone(),
        };
        let hover = window.use_state(cx, |_, _| false);
        let hovered = *hover.read(cx);
        let unit = |n| px(n) * interface_scale(window);
        let track_width = unit(8.);
        let bar = Scrollbar::vertical(&handle)
            .mode(ScrollbarMode::Always)
            .styles(|s| {
                s.track(|t| t.width(track_width))
                    .thumb(|t| {
                        t.radius(unit(3.))
                            // A split Project tile can have less than 48 px of track.
                            .min_length(unit(18.))
                            .inset(unit(2.))
                            .width(unit(if hovered { 5. } else { 2. }))
                            .bg(rgb(if hovered {
                                THEME.colors.faint
                            } else {
                                THEME.colors.strong_border
                            }))
                    })
                    .thumb_hover(|t| t.width(unit(5.)).bg(rgb(THEME.colors.label)))
                    .thumb_active(|t| t.width(unit(5.)).bg(rgb(THEME.colors.text)))
            });
        div()
            .id("scroll-viewport")
            .relative()
            .size_full()
            .when(form, |viewport| {
                // Keep the focused field open while the scrollbar handles the press.
                let scroll = handle.clone();
                viewport.capture_any_mouse_down(move |event, window, _| {
                    if event.button == gpui::MouseButton::Left
                        && scroll.max_offset().y > px(0.)
                        && event.position.x >= scroll.bounds().right() - track_width
                    {
                        window.prevent_default();
                    }
                })
            })
            .on_hover(move |inside, _, cx| {
                hover.update(cx, |state, cx| {
                    *state = *inside;
                    cx.notify();
                })
            })
            .child(
                self.content
                    .size_full()
                    .when(form, |s| {
                        s.on_action(crate::scrollable_form::reveal_section(handle.clone(), None))
                    })
                    .overflow_y_scroll()
                    .track_scroll(&handle),
            )
            .child(bar)
    }
}

pub(crate) fn reveal(
    scroll: &ScrollHandle,
    bounds: gpui::Bounds<gpui::Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let viewport = scroll.bounds();
    // A row taller than the viewport cannot show both edges. Keep its top
    // stable instead of alternating between the edges on each keystroke.
    let delta = if bounds.size.height > viewport.size.height || bounds.top() < viewport.top() {
        viewport.top() - bounds.top()
    } else {
        (viewport.bottom() - bounds.bottom()).min(px(0.))
    };
    if delta != px(0.) {
        let mut offset = scroll.offset();
        offset.y += delta;
        scroll.set_offset(offset);
        window.defer(cx, |window, _| window.refresh());
    }
}
