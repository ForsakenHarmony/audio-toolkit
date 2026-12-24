use audio_toolkit_cpal::devices::{Host, SupportedBufferSize};
use audio_toolkit_theme::{ui, THEME};
use audio_toolkit_ui::{row, Form};
use gpui::{div, prelude::*, rgb, uniform_list, Div};

pub(super) fn capabilities(
    host: &Host,
    input: Option<usize>,
    output: Option<usize>,
    form: &Form,
) -> Div {
    let inputs = input.and_then(|i| host.devices[i].input.as_ref().ok());
    let outputs = output.and_then(|i| host.devices[i].output.as_ref().ok());
    let rows: Vec<_> = inputs
        .into_iter()
        .flatten()
        .map(|r| ("In", *r))
        .chain(outputs.into_iter().flatten().map(|r| ("Out", *r)))
        .collect();
    let mut details = div().flex().flex_col();
    if !rows.is_empty() {
        let (title, limit) = if host.name == "PipeWire" {
            ("Reported stream formats", 4)
        } else {
            ("Supported formats", 7)
        };
        let height = rows.len().min(limit) as f32 * 18.;
        details = details.child(form.heading(title)).child(
            form.group()
                .child(
                    columns(["I/O", "Ch", "Format", "Rate (Hz)", "Buffer (frames)"])
                        .text_color(rgb(THEME.colors.muted)),
                )
                .child(
                    uniform_list("formats", rows.len(), move |range, _, _| {
                        range
                            .map(|index| {
                                let (direction, r) = rows[index];
                                let rate = interval(r.min_sample_rate(), r.max_sample_rate());
                                let buffer = match r.buffer_size() {
                                    SupportedBufferSize::Range { min, max } => interval(*min, *max),
                                    SupportedBufferSize::Unknown => "Unknown".into(),
                                };
                                columns([
                                    direction,
                                    &r.channels().to_string(),
                                    &r.sample_format().to_string(),
                                    &rate,
                                    &buffer,
                                ])
                            })
                            .collect()
                    })
                    .h(ui(height)),
                ),
        );
    }
    let mut warnings = host.warnings.clone();
    for device in &host.devices {
        match (&device.input, &device.output) {
            (Err(a), Err(b)) if a == b => warnings.push(format!("{} · {a}", device.name)),
            (input, output) => {
                for (direction, caps) in [("input", input), ("output", output)] {
                    if let Err(error) = caps {
                        warnings.push(format!("{} {direction} · {error}", device.name));
                    }
                }
            }
        }
    }
    details.when(!warnings.is_empty(), |d| {
        d.child(form.heading("Unavailable")).child(
            div()
                .id("device-errors")
                .max_h(ui(72.))
                .overflow_y_scroll()
                .whitespace_normal()
                .text_color(rgb(THEME.colors.muted))
                .children(warnings.into_iter().map(|message| div().child(message))),
        )
    })
}

fn interval(min: u32, max: u32) -> String {
    if min == max {
        min.to_string()
    } else {
        format!("{min}–{max}")
    }
}

fn columns(values: [&str; 5]) -> Div {
    row().text_size(ui(THEME.font.compact)).children(
        values
            .into_iter()
            .zip([23., 24., 44., 104., 94.])
            .map(|(value, width)| div().w(ui(width)).child(value.to_owned())),
    )
}
