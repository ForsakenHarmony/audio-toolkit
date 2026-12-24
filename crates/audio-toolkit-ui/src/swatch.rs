use audio_toolkit_theme::ui;
use gpui::{div, prelude::*, rgb, Div};

/// A small solid or dashed line in the caller's color.
pub fn swatch(color: u32, dashed: bool) -> Div {
    let line = div().flex_none().h(ui(2.));
    if dashed {
        line.flex()
            .gap(ui(2.))
            .children((0..4).map(|_| div().size(ui(2.)).bg(rgb(color))))
    } else {
        line.w(ui(11.)).bg(rgb(color))
    }
}
