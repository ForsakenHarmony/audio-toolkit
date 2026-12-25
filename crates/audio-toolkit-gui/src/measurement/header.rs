use super::{traces::magnitude_at, MeasurementWorkspace, View};
use audio_toolkit_analysis::{ChannelRole, Measurement};
use audio_toolkit_audio_ui::{impulse_peak_readout, magnitude_readout, trace_key};
use audio_toolkit_theme::{ui, THEME};
use audio_toolkit_tiling::{
    header::{row, setting},
    DropdownHost, Host, Pane, Tile,
};
use audio_toolkit_ui::{tooltip_label, Dropdown};
use gpui::{div, prelude::*, rgb, Context, Div};

const RANGES: [f32; 3] = [12., 18., 24.];
const DURATIONS: [Option<u32>; 4] = [None, Some(12), Some(24), Some(50)];

impl MeasurementWorkspace {
    pub(super) fn plot_header(
        &self,
        head: Div,
        tile: Tile<View>,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let magnitude = tile.pane == View::Magnitude;
        let scale = if magnitude {
            Dropdown::new(
                "range",
                "Magnitude range",
                &["±12 dB", "±18 dB", "±24 dB"],
                RANGES
                    .iter()
                    .position(|&v| v == tile.settings.range_db)
                    .unwrap(),
            )
        } else {
            Dropdown::new(
                "duration",
                "Impulse duration",
                &["Full", "12 ms", "24 ms", "50 ms"],
                DURATIONS
                    .iter()
                    .position(|&v| v == tile.settings.duration_ms)
                    .unwrap(),
            )
        };
        let show_scale = width > 215. || self.has_open_dropdown(tile.id);
        let legend = self.legend(tile.pane, width, show_scale);
        head.child(legend).when(show_scale, |head| {
            head.child(self.dropdown(
                tile.id,
                scale,
                setting(scale.value()),
                cx,
                move |this, index, _| {
                    this.tiling_mut().edit_settings(tile.id, |s| {
                        if magnitude {
                            s.range_db = RANGES[index]
                        } else {
                            s.duration_ms = DURATIONS[index]
                        }
                    });
                },
            ))
        })
    }

    fn legend(&self, pane: View, width: f32, show_scale: bool) -> Div {
        let legend = row()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .justify_center()
            .gap(ui(8.))
            .text_color(rgb(THEME.colors.muted));
        let mut visible: Vec<_> = self.project.visible().collect();
        let count = visible.len();
        if count == 0 {
            return legend.when(width >= 350., |row| {
                if self.project.sweeps().is_empty() {
                    row.debug_selector(|| "empty-measurement".into())
                        .child("No measurements yet")
                } else {
                    row.child("No visible sweeps")
                }
            });
        }

        // Reserve the tile title, scale and actions. Drop readings before
        // abbreviating names, then reserve space for the overflow count.
        let available = (width - if show_scale { 185. } else { 105. }).max(48.);
        let values = count as f32 * 135. <= available;
        let compact = count as f32 * 78. > available;
        let limit = if count as f32 * 48. > available {
            ((available - 50.) / 48.).max(1.) as usize
        } else {
            count
        };
        if let Some(position) = visible
            .iter()
            .position(|(i, _, _)| Some(*i) == self.project.selection())
        {
            if position >= limit {
                visible[limit - 1] = visible[position];
            }
        }
        let entries = visible.into_iter().take(limit).map(|(index, color, m)| {
            let name = if compact {
                format!("#{}", index + 1)
            } else {
                self.project.label(index)
            };
            let reading = values.then(|| {
                if pane == View::Magnitude {
                    magnitude_readout(magnitude_at(m.transfer_function(), self.cursor_hz))
                } else {
                    impulse_peak_readout(m.impulse_peak().map(|peak| peak.seconds))
                }
            });
            let key = trace_key(color, name, reading)
                .max_w(ui(if values {
                    135.
                } else if compact {
                    48.
                } else {
                    78.
                }))
                .debug_selector(move || format!("{}-sweep-{}", pane.key(), index + 1))
                .when(count == 1, |key| key.min_w(ui(48.)));
            if count == 1 {
                tooltip_label("trace-source", key, recorded_input(m))
                    .focusable()
                    .into_any_element()
            } else {
                key.into_any_element()
            }
        });
        legend
            .debug_selector(|| "plot-legend".into())
            // Leave room for a numbered swatch and a two-digit overflow count.
            .min_w(ui(if limit < count { 72. } else { 48. }))
            .children(entries)
            .when(limit < count, |row| {
                row.child(
                    div()
                        .flex_none()
                        .debug_selector(|| "legend-overflow".into())
                        .child(if available < 98. {
                            format!("+{}", count - limit)
                        } else {
                            format!("+{} more", count - limit)
                        }),
                )
            })
    }
}

pub(super) fn recorded_input(m: &Measurement) -> String {
    let recording = m.source();
    format!(
        "{} · {} · {}",
        recording.config().host,
        recording.streams().input.device_description,
        m.channel(ChannelRole::Measurement).description
    )
}
