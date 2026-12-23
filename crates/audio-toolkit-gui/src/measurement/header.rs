use super::{traces::magnitude_at, MeasurementWorkspace, View};
use audio_toolkit_analysis::{ChannelRole, Measurement};
use audio_toolkit_audio_ui::trace_key;
use audio_toolkit_theme::THEME;
use audio_toolkit_tiling::{
    header::{row, setting},
    DropdownHost, Host, Pane, Tile,
};
use audio_toolkit_ui::Dropdown;
use gpui::{div, prelude::*, px, rgb, Context, Div};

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
        let legend = self.legend(tile.pane, width);
        head.child(legend).when(width > 215., |head| {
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

    pub(super) fn legend_name(&self, m: &Measurement, width: f32) -> String {
        let recording = m.source();
        let hardware_selected = matches!(
            self.project.setup.devices,
            crate::capture::Devices::Hardware(_)
        );
        let mut name = m.channel(ChannelRole::Measurement).description.clone();
        if width >= 540. || hardware_selected {
            name = format!("{} · {name}", recording.streams().input.device_description);
        }
        if hardware_selected {
            name = format!("{} · {name}", recording.config().host);
        }
        let rate = recording.config().rate_hz;
        if rate != self.project.setup.rate_hz() {
            name.push_str(&format!(
                " · {}",
                audio_toolkit_plots::format_hz(rate as f32)
            ));
        }
        name
    }

    fn legend(&self, pane: View, width: f32) -> Div {
        let legend = row()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .justify_center()
            .gap(px(8.))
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
        let available = (width - if width > 215. { 185. } else { 105. }).max(48.);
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
                super::project::sweep_name(index)
            };
            let source = (count == 1 && width >= 385.).then(|| self.legend_name(m, width));
            let reading = values.then(|| {
                if pane == View::Magnitude {
                    magnitude_at(m.transfer_function(), self.cursor_hz)
                        .map(|db| format!("{db:+.2} dB"))
                } else {
                    m.impulse_peak()
                        .map(|p| format!("{:.2} ms", p.seconds * 1000.))
                }
                .unwrap_or_else(|| "—".into())
            });
            trace_key(color, name, source, reading)
                .debug_selector(move || format!("{}-sweep-{}", pane.key(), index + 1))
                .when(count == 1, |key| key.min_w(px(48.)))
        });
        legend
            .debug_selector(|| "plot-legend".into())
            // Leave room for a numbered swatch and a two-digit overflow count.
            .min_w(px(if limit < count { 72. } else { 48. }))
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
