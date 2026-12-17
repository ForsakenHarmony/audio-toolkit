//! Simulated controls for the comparison workspace. No device or playback is opened.
mod delay;
mod drag;
mod dropdown;
mod live;
mod meter;
#[cfg(all(test, debug_assertions))]
mod tests;
mod transfer;
mod transport;

use crate::theme::{BAR, INK};
use audio_toolkit_ui::{button, control_bounds, leader, row};
use gpui::{div, prelude::*, px, rgb, Div, Window};

pub(crate) use delay::DelayEdit;
pub(crate) use drag::Drag;
pub(crate) use transport::Transport;

const VALUE: u32 = 0xbcbcbf;
const CAPTION: u32 = 0xaaaaaa;
const FIELD: u32 = 0x333335;

struct Spacing {
    padding: f32,
    gap: f32,
    heading: f32,
}

impl Spacing {
    fn for_window(window: &Window) -> Self {
        if window.viewport_size().height <= px(crate::theme::COMPACT_HEIGHT) {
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

    fn group(&self) -> Div {
        div()
            .flex()
            .flex_col()
            .flex_none()
            .px(px(7.))
            .py(px(self.padding))
            .rounded(px(5.))
            .bg(rgb(BAR))
    }
}

fn body() -> Div {
    div()
        .flex()
        .flex_col()
        .size_full()
        .px(px(7.))
        .pt(px(3.))
        .pb(px(4.))
        .text_color(rgb(INK))
        .whitespace_nowrap()
}
