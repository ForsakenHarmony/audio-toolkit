use super::{traces::magnitude_at, MeasurementWorkspace, View};
use audio_toolkit_measurement::{ChannelRole, Measurement};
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
        let legend = row()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .justify_center()
            .gap(px(6.))
            .text_color(rgb(THEME.colors.muted));
        let legend = match &self.project.latest {
            Some(m) => legend
                .when(self.project.showing_previous(), |row| {
                    row.debug_selector(move || format!("previous-{}", tile.pane.key()))
                        .min_w(px(48.))
                        .child(if width >= 540. {
                            "Last successful sweep"
                        } else {
                            "Previous"
                        })
                })
                .when(width >= 385., |row| {
                    row.children(self.legend(m, magnitude, width))
                }),
            None if width >= 350. => legend
                .debug_selector(|| "empty-measurement".into())
                .child("No measurements yet"),
            _ => legend,
        };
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

    fn legend(&self, m: &Measurement, magnitude: bool, width: f32) -> [Div; 3] {
        let mut name = m.channel(ChannelRole::Measurement).description.clone();
        if matches!(
            self.project.setup.devices,
            crate::capture::Devices::Hardware(_)
        ) {
            name = format!("{} · {name}", m.source().config().host);
        } else if width >= 540. {
            name = format!("{} · {name}", m.source().config().input_device);
        }
        let rate = m.source().config().rate_hz;
        if rate != self.project.setup.rate_hz() {
            name.push_str(&format!(
                " · {}",
                audio_toolkit_plots::format_hz(rate as f32)
            ));
        }
        let value = if magnitude {
            magnitude_at(m.transfer_function(), self.cursor_hz)
                .map(|p| format!("{:+.2} dB", p.value))
        } else {
            m.impulse_peak()
                .map(|p| format!("Peak · {:.2} ms", p.seconds * 1000.))
        };
        [
            div()
                .w(px(11.))
                .h(px(2.))
                .bg(rgb(THEME.colors.signal))
                .flex_none(),
            div()
                .min_w_0()
                .truncate()
                .text_color(rgb(THEME.colors.text))
                .child(name),
            div()
                .flex_none()
                .text_color(rgb(THEME.colors.signal))
                .children(value),
        ]
    }
}
