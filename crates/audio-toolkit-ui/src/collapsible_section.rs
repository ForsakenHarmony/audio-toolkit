use crate::{details_table, menu_chevron, reveal_on_tab};
use audio_toolkit_theme::{ui, THEME};
use gpui::{div, prelude::*, radians, rgb, App, Div, Transformation, Window};
use gpui_base::AccordionTrigger;
use std::f32::consts::FRAC_PI_2;

/// The caller owns expansion and can reject a change while a field is invalid.
pub fn collapsible_section(
    id: &'static str,
    title: &'static str,
    expanded: bool,
    on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
    content: impl FnOnce() -> Div,
) -> Div {
    let chevron = menu_chevron(false).when(!expanded, |icon| {
        icon.with_transformation(Transformation::rotate(radians(-FRAC_PI_2)))
    });
    let header = AccordionTrigger::new(id)
        .open(expanded)
        .on_change(move |open, _, window, cx| on_change(&open, window, cx))
        .debug_selector(move || id.into())
        .aria_label(title)
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .hover(|s| s.bg(rgb(THEME.colors.hover)))
        .active(|s| s.bg(rgb(THEME.colors.pressed)))
        .focus_visible(|s| {
            s.bg(rgb(THEME.colors.focus()))
                .text_color(rgb(THEME.colors.emphasis))
        })
        .flex()
        .items_center()
        .w_full()
        .min_h(ui(21.))
        .px(ui(6.))
        .gap(ui(5.))
        .font_weight(THEME.font.bold)
        .border_b_1()
        .border_color(gpui::transparent_black())
        .when(expanded, |s| s.border_color(rgb(THEME.colors.border)))
        .child(chevron)
        .child(div().min_w_0().whitespace_normal().child(title));

    details_table(reveal_on_tab(div().child(header))).when(expanded, |table| table.child(content()))
}
