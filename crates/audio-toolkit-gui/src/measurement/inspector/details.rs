use super::{InspectorFields, MeasurementWorkspace, SweepItem};
use audio_toolkit_project::{MeasurementDetails, ProjectError};
use audio_toolkit_shell::WorkspaceHost;
use audio_toolkit_theme::{ui, THEME};
use audio_toolkit_tiling::TileId;
use audio_toolkit_ui::{
    button, details_table, reveal_on_tab, text_field, EditorStyle, InlineEditor,
};
use gpui::{div, prelude::*, rgb, Context, Div, Entity, Focusable, Subscription, Window};

#[derive(Default)]
pub(in crate::measurement) struct Details {
    expanded: bool,
    workspace_size: gpui::Size<gpui::Pixels>,
    reveal: std::cell::Cell<bool>,
    pub(in crate::measurement) editing: Option<Editing>,
}

impl Details {
    // The workspace size accounts for both window resizing and global interface zoom.
    pub(in crate::measurement) fn update_workspace_size(&mut self, size: gpui::Size<gpui::Pixels>) {
        if self.editing.is_some() && size != self.workspace_size {
            self.reveal.set(true);
        }
        self.workspace_size = size;
    }
}

pub(in crate::measurement) struct Editing {
    tile: TileId,
    id: usize,
    field: Field,
    input: Entity<InlineEditor>,
    error: Option<&'static str>,
    _blur: Subscription,
}

#[derive(Clone, Copy, PartialEq)]
enum Field {
    Speaker,
    Position,
    Horizontal,
    Vertical,
    Distance,
    Notes,
}

impl Field {
    fn label(self) -> (&'static str, &'static str) {
        match self {
            Self::Speaker => ("speaker", "Speaker or driver"),
            Self::Position => ("position-name", "Position name"),
            Self::Horizontal => ("horizontal", "Horizontal (°)"),
            Self::Vertical => ("vertical", "Vertical (°)"),
            Self::Distance => ("distance", "Distance (m)"),
            Self::Notes => ("notes", "Notes"),
        }
    }

    fn value(self, details: &MeasurementDetails) -> String {
        let position = &details.position;
        match self {
            Self::Speaker => return details.speaker.clone(),
            Self::Position => return position.name.clone(),
            Self::Horizontal => position.horizontal_degrees,
            Self::Vertical => position.vertical_degrees,
            Self::Distance => position.distance_m,
            Self::Notes => return details.notes.clone(),
        }
        .map(|v| v.to_string())
        .unwrap_or_default()
    }

    fn update(self, details: &mut MeasurementDetails, text: &str) -> Result<(), &'static str> {
        let number = || -> Result<Option<f64>, &'static str> {
            if text.is_empty() {
                return Ok(None);
            }
            let value = text
                .replace(',', ".")
                .parse::<f64>()
                .map_err(|_| "Enter a number")?;
            Ok(Some(if value == 0. { 0. } else { value }))
        };
        match self {
            Self::Speaker => details.speaker = text.into(),
            Self::Position => details.position.name = text.into(),
            Self::Horizontal => details.position.horizontal_degrees = number()?,
            Self::Vertical => details.position.vertical_degrees = number()?,
            Self::Distance => details.position.distance_m = number()?,
            Self::Notes => details.notes = text.into(),
        }
        Ok(())
    }
}

impl MeasurementWorkspace {
    pub(super) fn measurement_details(
        &self,
        tile: TileId,
        item: &SweepItem,
        fields: &InspectorFields,
        cx: &mut Context<Self>,
    ) -> Div {
        use Field::*;
        let expanded = self.details.expanded;
        let action = if expanded { "Collapse" } else { "Expand" };
        let toggle = button("position-notes", action)
            .accessibility_label(format!("{action} position and notes"))
            .px(ui(4.))
            .on_click(cx.listener(|this, _, _, cx| {
                this.details.expanded = !this.details.expanded;
                cx.notify();
            }));
        let captured = jiff::Timestamp::try_from(item.captured_at)
            .map(|t| t.strftime("%Y-%m-%d %H:%M:%S UTC").to_string())
            .unwrap_or_else(|_| "Unavailable".into());
        let header = fields
            .header("Position and notes")
            .when(fields.stacked, |s| s.flex_col().items_start())
            .justify_between()
            .child(toggle);
        details_table(reveal_on_tab(header))
            .child(fields.field(0, "Captured", captured))
            .when(expanded, |table| {
                table.pb(ui(3.)).children(
                    [Speaker, Position, Horizontal, Vertical, Distance, Notes]
                        .into_iter()
                        .map(|field| self.detail_field(tile, item, field, fields.stacked, cx)),
                )
            })
            // Saved text and validation errors can move the focused field.
            .when(self.details.reveal.take(), |table| {
                table.on_children_prepainted(|_, window, cx| {
                    audio_toolkit_ui::reveal_focus(window, cx);
                })
            })
    }

    fn detail_field(
        &self,
        tile: TileId,
        item: &SweepItem,
        field: Field,
        stacked: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let (key, label) = field.label();
        let id = item.id;
        let stacked = stacked || field == Field::Notes;
        let row = div()
            .flex()
            .px(ui(6.))
            .pt(ui(3.))
            .gap(ui(3.))
            .when_else(stacked, |s| s.flex_col(), |s| s.items_center())
            .child(
                div()
                    .when(!stacked, |s| s.w(ui(88.)))
                    .text_color(rgb(THEME.colors.label))
                    .child(label),
            );
        let control = div()
            .min_w_0()
            .when_else(stacked, |s| s.w_full(), |s| s.flex_1());
        if let Some(edit) = self
            .details
            .editing
            .as_ref()
            .filter(|e| e.tile == tile && e.field == field && e.id == id)
        {
            let control = control.child(Self::name_input(
                &edit.input,
                &self.focus,
                Self::finish_detail,
                cx,
            ));
            if let Some(error) = edit.error {
                let message = div()
                    .id("detail-error")
                    .role(gpui::Role::Alert)
                    .debug_selector(|| "detail-error".into())
                    .whitespace_normal()
                    .text_color(rgb(THEME.plot.reference))
                    .child(error);
                // A short pane may only fit the input and its error together.
                if stacked {
                    return row.child(reveal_on_tab(control.child(message)));
                }
                return reveal_on_tab(div().child(row.child(control)).child(message.px(ui(6.))));
            }
            return reveal_on_tab(row.child(control));
        }
        let trigger = text_field(
            key,
            label,
            field.value(item.details),
            self.project.busy(),
            cx,
            move |this, window, cx| this.begin_detail(tile, id, field, window, cx),
        );
        reveal_on_tab(row.child(control.child(trigger)))
    }

    fn begin_detail(
        &mut self,
        tile: TileId,
        id: usize,
        field: Field,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.finish_detail(false, window, cx) {
            return;
        }
        let Ok(details) = self.project.details(id) else {
            return;
        };
        let value = field.value(details);
        let input = cx.new(|cx| {
            InlineEditor::new(
                "detail-editor",
                field.label().1,
                &value,
                EditorStyle::Field,
                usize::MAX,
                cx,
            )
        });
        let focus = input.read(cx).focus_handle(cx);
        let blur = Self::on_name_blur(&focus, window, cx, |this, window, cx| {
            // GPUI keeps the field focused when the user switches apps.
            if window.is_window_active() {
                this.finish_detail(false, window, cx);
            }
        });
        self.details.editing = Some(Editing {
            tile,
            field,
            id,
            input,
            error: None,
            _blur: blur,
        });
        self.details.reveal.set(true);
        window.focus(&focus, cx);
        cx.notify();
    }

    fn finish_detail(&mut self, cancel: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(mut edit) = self.details.editing.take() else {
            return true;
        };
        cx.notify();
        if cancel {
            return true;
        }
        // The sweep may have been removed before the editor lost focus.
        let Ok(mut details) = self.project.details(edit.id).cloned() else {
            return true;
        };
        let input = edit.input.read(cx);
        let result = edit
            .field
            .update(&mut details, input.text().trim())
            .and_then(|()| {
                self.project
                    .set_details(edit.id, details)
                    .map_err(|error| match error {
                        ProjectError::InvalidDistance => "Enter 0 m or more",
                        ProjectError::InvalidAngle => "Enter a finite angle",
                        _ => "Measurement unavailable",
                    })
            });
        if let Err(message) = result {
            edit.error = Some(message);
            self.details.reveal.set(true);
            window.focus(&input.focus_handle(cx), cx);
            self.details.editing = Some(edit);
            return false;
        }
        self.details.reveal.set(window.last_input_was_keyboard());
        true
    }
}
