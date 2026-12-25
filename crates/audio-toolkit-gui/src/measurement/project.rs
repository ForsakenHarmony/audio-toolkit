mod commands;
mod drag;
mod edit;
mod navigation;
mod preview;
mod recovery;
mod waveform;

use super::MeasurementWorkspace;
use crate::capture::{Analysis, FolderId, Row, SweepItem};
use audio_toolkit_analysis::AnalysisError;
use audio_toolkit_audio_ui::impulse_peak_readout;
use audio_toolkit_theme::{ui, THEME};
use audio_toolkit_tiling::{Rect, TileId};
use audio_toolkit_ui::{
    dim_tree_content, selection_tree, tooltip_label, tree_action, tree_actions, tree_branch,
    tree_folder, tree_header, tree_item, tree_row, tree_value, visibility_toggle, TREE_GUTTER,
    TREE_VALUE_GAP, VISIBILITY_WIDTH,
};
use gpui::{div, prelude::*, rgb, Context, Div};

fn peak_gap(compact: bool) -> f32 {
    if compact {
        1.
    } else {
        TREE_VALUE_GAP
    }
}

#[derive(Default)]
pub(super) struct ProjectTree {
    collapsed: std::collections::HashSet<FolderId>,
    folder_focus: Option<FolderId>,
    anchor: Option<usize>,
    pub(super) editing: Option<edit::Editing>,
}

impl MeasurementWorkspace {
    pub(super) fn project_tree(&self, tile: TileId, rect: Rect, cx: &mut Context<Self>) -> Div {
        let compact = rect.w < 230.;
        let headings = rect.h >= 100.;
        let sweeps = self.project.sweeps();
        let order = self.rows();
        let cursor = self.cursor();
        let detail = matches!(cursor, Row::Sweep(i) if matches!(self.project.sweep(i).analysis, Analysis::Failed(_)));
        let mut selection = order
            .iter()
            .position(|row| *row == cursor)
            .map(|pos| (pos, detail));
        let edit = self.tree.editing.as_ref().filter(|e| e.tile == tile);
        let empty = sweeps.is_empty() && order.len() == 1 && edit.is_none();
        let tree = if empty {
            div()
                .p(ui(7.))
                .text_color(rgb(THEME.colors.muted))
                .child("No sweeps yet")
                .into_any_element()
        } else {
            let mut rows: Vec<_> = order
                .iter()
                .map(|&row| {
                    let key = match row {
                        Row::Folder(f) => ("project-folder", f.0),
                        Row::Sweep(i) => ("project-sweep", i),
                    };
                    let content = if let Some(e) = edit.filter(|e| e.row == Some(row)) {
                        self.name_editor(e, cx)
                    } else {
                        let content = match row {
                            Row::Folder(f) => {
                                let name = self.project.folder(f).name.clone();
                                let folder = tree_folder(
                                    ("folder", f.0),
                                    name.clone(),
                                    !self.tree.collapsed.contains(&f),
                                )
                                .debug_selector(move || name)
                                .when(cursor == row, |s| {
                                    s.aria_active_descendant().bg(rgb(THEME.colors.selected()))
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.toggle_folder(f);
                                    cx.notify();
                                }));
                                div().child(folder)
                            }
                            Row::Sweep(i) => tree_branch(self.sweep_row(
                                tile,
                                i,
                                self.project.sweep(i),
                                compact,
                                cx,
                            )),
                        };
                        let folder = self.parent(row);
                        self.drop_target(content, tile, Some(folder), cx)
                            .on_mouse_down(
                                gpui::MouseButton::Right,
                                cx.listener(
                                    move |this, event: &gpui::MouseDownEvent, window, cx| {
                                        this.context_menu(
                                            tile,
                                            Some(row),
                                            event.position,
                                            window,
                                            cx,
                                        );
                                    },
                                ),
                            )
                    };
                    (key.into(), content)
                })
                .collect();
            if let Some(e) = edit.filter(|e| e.row.is_none()) {
                selection = Some((rows.len(), false));
                rows.push(("new-folder".into(), self.name_editor(e, cx)));
            }
            let view = cx.entity();
            selection_tree(
                "Project items",
                rect.h - if headings { 18. } else { 0. },
                selection,
                rows,
                move |event, scroll, window, cx| {
                    view.update(cx, |this, cx| {
                        this.tree_key(tile, event, scroll, window, cx)
                    })
                },
            )
            .into_any_element()
        };
        div()
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                    this.context_menu(tile, None, event.position, window, cx);
                }),
            )
            .flex()
            .flex_col()
            .size_full()
            .when(headings, |s| {
                s.child(
                    tree_header(TREE_GUTTER, peak_gap(compact))
                        .child(if compact { "ID" } else { "Name" })
                        .child(div().debug_selector(|| "peak-heading".into()).child("Peak")),
                )
            })
            .child(tree)
            .when(cx.has_active_drag(), |s| {
                s.child(
                    self.drop_target(
                        tree_actions()
                            .debug_selector(|| "drop-new-folder".into())
                            .child("New folder…"),
                        tile,
                        None,
                        cx,
                    ),
                )
            })
            .when(!cx.has_active_drag() && !sweeps.is_empty(), |s| {
                s.child(
                    tree_actions()
                        .child(
                            tree_action("solo", "Solo")
                                .disabled(!self.project.can_solo())
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.project.solo();
                                    cx.notify();
                                })),
                        )
                        .child(
                            tree_action("show-all", "Show all")
                                .disabled(!sweeps.iter().any(|item| item.measurement().is_some()))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.project.show_all();
                                    cx.notify();
                                })),
                        ),
                )
            })
    }

    fn sweep_row(
        &self,
        tile: TileId,
        index: usize,
        item: &SweepItem,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let number = index + 1;
        let name = self.project.label(index);
        let highlighted = self.project.selected_ids().contains(&index);
        let selected = self.project.selection() == Some(index);
        let input = item.input();
        let rate = item.recording.streams().input.rate_hz;
        let status = match &item.analysis {
            Analysis::Pending => "Analyzing".into(),
            Analysis::Failed(AnalysisError::Truncated) => "Short tail".into(),
            Analysis::Failed(_) => "Failed".into(),
            Analysis::Complete(m) => {
                impulse_peak_readout(m.impulse_peak().map(|peak| peak.seconds))
            }
        };
        let has_traces = item.measurement().is_some();
        let dim = |s: Div| s.when(has_traces && item.hidden, dim_tree_content);
        let row = tree_item(
            ("sweep", index),
            format!("{name}, {status}"),
            highlighted,
            self.cursor() == Row::Sweep(index),
            peak_gap(compact),
        )
        .debug_selector(move || format!("sweep-{number}"))
        .when(compact, |row| {
            row.pl(ui(1.)).gap(ui(1.)).text_size(ui(THEME.font.caption))
        })
        .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, cx| {
            let mods = event.modifiers();
            this.pick(index, mods.shift, mods.control || mods.platform, true);
            cx.notify();
        }))
        .when(!self.project.busy(), |s| self.drag_source(s, index, cx))
        .child(dim(div()
            .w(ui(4.))
            .h(ui(12.))
            .flex_none()
            .bg(rgb(item.color))))
        .child(dim(if compact {
            let id = format!("#{number}");
            div()
                .flex_grow(1.)
                .flex_shrink_0()
                .child(id.clone())
                .debug_selector(move || id)
        } else {
            div().flex_1().min_w_0().truncate().child(name.clone())
        }))
        .when(rate != self.project.setup().rate_hz(), |row| {
            let rate = format!("{} kHz", rate as f64 / 1000.);
            let marker = div()
                .debug_selector(move || format!("rate-mismatch-{number}"))
                .text_color(rgb(THEME.colors.accent));
            row.child(if compact {
                marker.child(tooltip_label(
                    "recorded-rate",
                    "●",
                    format!("Recorded at {rate}"),
                ))
            } else {
                marker.child(rate)
            })
        })
        .when(input.reached_full_scale, |row| {
            row.child(tooltip_label(
                "input-warning",
                div().text_color(rgb(THEME.plot.reference)).child("⚠"),
                super::CLIPPING_TOOLTIP,
            ))
        })
        .child(
            tree_value(if compact { 45. } else { 60. })
                .map(dim)
                .debug_selector(move || format!("status-{number}"))
                .when(compact, |s| s.text_size(ui(THEME.font.small)))
                .when(matches!(item.analysis, Analysis::Failed(_)), |s| {
                    s.text_color(rgb(THEME.plot.reference))
                })
                .child(status),
        );
        let row = tree_row(index.is_multiple_of(2), highlighted)
            .child(row)
            .when(has_traces, |row| {
                row.child(visibility_toggle(
                    number,
                    &name,
                    !item.hidden,
                    cx.listener(move |this, _, _, cx| {
                        this.project.toggle_visibility(index);
                        cx.notify();
                    }),
                ))
            })
            .when(!has_traces, |row| row.pr(ui(VISIBILITY_WIDTH)));
        match &item.analysis {
            Analysis::Failed(error) if selected => div()
                .child(row)
                .child(self.recovery_row(tile, index, item, error, compact, cx)),
            _ => row,
        }
    }
}
