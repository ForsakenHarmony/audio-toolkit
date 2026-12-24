use super::{Menu, Menus, DROPDOWN_PRIORITY};
use crate::{
    scale::{InterfaceScale, PERCENTAGES},
    title_bar, WorkspaceHost,
};
use audio_toolkit_theme::{ui, THEME};
use audio_toolkit_ui::{button, dropdown_field, field, row, switch, Dropdown, Form, Navigation};
use gpui::{div, prelude::*, px, rgb, AnyElement, Context, Div, Window};

/// The same live controls appear in the device dropdown and in Settings.
pub struct AudioSetup {
    pub fields: Div,
    pub action: AnyElement,
}

impl AudioSetup {
    pub(crate) fn dropdown(self, form: &Form, window: &Window) -> impl IntoElement {
        audio_toolkit_ui::scrollable_fields(
            div()
                .id("audio-setup")
                .debug_selector(|| "audio-setup".into())
                .flex()
                .flex_col()
                .w(ui(334.))
                .max_h(
                    window.viewport_size().height
                        - px(64.) * audio_toolkit_theme::interface_scale(window),
                )
                .px(ui(3.))
                .pb(ui(3.))
                .gap(ui(form.gap))
                .child(form.heading("Audio setup").flex_none().child(self.action))
                .child(self.fields.flex_none()),
        )
    }
}

pub(crate) fn dialog<H: WorkspaceHost>(
    host: &H,
    page: Menu,
    window: &Window,
    cx: &Context<H>,
) -> Div {
    let title = host.title();
    let form = Form::for_window(window);
    let tabs = &title.menus.read(cx).settings_tabs;
    let focused = tabs.is_focused(window) && window.last_input_was_keyboard();
    let tab = |id: &'static str, label: &'static str, target| {
        let active = page == target;
        let menus = title.menus.clone();
        title_bar::layout_label(label, active)
            .id(id)
            .debug_selector(move || id.to_owned())
            .role(gpui::Role::Tab)
            .aria_label(label)
            .aria_selected(active)
            .when(active, |s| s.aria_active_descendant())
            .when(active && focused, |s| s.bg(rgb(THEME.colors.focus())))
            .h(ui(19.))
            .when(!active, |s| {
                s.cursor_pointer().hover(|s| s.bg(rgb(THEME.colors.raised)))
            })
            .on_click(move |_, window, cx| {
                if !active {
                    Menus::set(&menus, Some(target), window, cx);
                }
            })
    };
    let pages = title.menus.clone();
    let header = row()
        .h(ui(27.))
        .px(ui(8.))
        .gap(ui(8.))
        .rounded_t(ui(THEME.radius.control))
        .bg(rgb(THEME.colors.base))
        .child(div().font_weight(THEME.font.bold).child("Settings"))
        .child(
            div()
                .w(ui(1.))
                .h(ui(15.))
                .bg(rgb(THEME.colors.strong_border)),
        )
        .child(
            row()
                .id("settings-tabs")
                .role(gpui::Role::TabList)
                .track_focus(tabs)
                .on_key_down(move |event, window, cx| {
                    let choices = [Menu::Settings, Menu::AudioSettings];
                    let index = usize::from(page == Menu::AudioSettings);
                    if let Some(next) = Navigation::Tabs.next_highlight(
                        &event.keystroke.key,
                        Some(index),
                        choices.len(),
                    ) {
                        if next != index {
                            Menus::set(&pages, Some(choices[next]), window, cx);
                        }
                        cx.stop_propagation();
                    }
                })
                .gap(ui(2.))
                .rounded(ui(THEME.radius.control))
                .bg(rgb(THEME.colors.subtle))
                .child(tab("settings-general", "General", Menu::Settings))
                .child(tab("settings-audio", "Audio setup", Menu::AudioSettings)),
        );
    let (fields, action) = if page == Menu::AudioSettings {
        let setup = host.audio_setup(&form, cx);
        (setup.fields, Some(setup.action))
    } else {
        (general(host, &form, cx), None)
    };
    let menus = title.menus.clone();
    let done = button("settings-done", "Done")
        .track_focus(&menus.read(cx).settings_done)
        .w(ui(64.))
        .on_click(move |_, window, cx| Menus::set(&menus, None, window, cx));
    div()
        .debug_selector(|| "settings-dialog".into())
        .flex()
        .flex_col()
        .min_w(ui(304.))
        .child(header)
        .child(audio_toolkit_ui::scrollable_fields(
            div()
                .id("settings-page")
                .min_w(ui(304.))
                .max_w(ui(334.))
                .min_h(ui(81.))
                .max_h(
                    window.viewport_size().height
                        - px(96.) * audio_toolkit_theme::interface_scale(window),
                )
                .px(ui(7.))
                .pt(ui(7.))
                .pb(ui(4.))
                .child(fields),
        ))
        .child(
            row()
                .h(ui(26.))
                .px(ui(7.))
                .children(action)
                .child(div().flex_1())
                .child(done),
        )
}

fn general<H: WorkspaceHost>(host: &H, form: &Form, cx: &Context<H>) -> Div {
    let title = host.title();
    let labels = PERCENTAGES.map(|n| format!("{n}%"));
    let options = labels.each_ref().map(String::as_str);
    let scale = Dropdown::new(
        "interface-scale",
        "Interface scale",
        &options,
        InterfaceScale::index(cx),
    )
    .in_popup(DROPDOWN_PRIORITY);
    let picker = scale.render(
        dropdown_field(scale.value().to_owned()).w(ui(124.)),
        title.scale_menu.as_ref(),
        cx,
        |host, menu| host.title_mut().scale_menu = menu,
        |_, index, cx| InterfaceScale::select(index, cx),
    );
    let owner = cx.weak_entity();
    let label = "Status bar shortcuts";
    let shortcuts = switch(label, label, title.show_shortcuts).on_change(move |on, _, _, cx| {
        let _ = owner.update(cx, |host, cx| {
            host.title_mut().show_shortcuts = on;
            cx.notify();
        });
    });
    div()
        .flex()
        .flex_col()
        .w(ui(290.))
        .child(
            form.group()
                .gap(ui(form.gap))
                .child(field("Interface scale", picker))
                .child(field(label, shortcuts)),
        )
        .when_some(host.plot_settings(form, cx), |s, plots| {
            s.child(form.heading("Plots")).child(plots)
        })
}
