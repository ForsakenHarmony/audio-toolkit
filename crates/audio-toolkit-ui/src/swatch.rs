use gpui::{div, prelude::*, px, rgb, Div};

/// A small solid or dashed line in the caller's color.
pub fn swatch(color: u32, dashed: bool) -> Div {
    let line = div().flex_none().h(px(2.));
    if dashed {
        line.flex()
            .gap(px(2.))
            .children((0..4).map(|_| div().size(px(2.)).bg(rgb(color))))
    } else {
        line.w(px(11.)).bg(rgb(color))
    }
}
