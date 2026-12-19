//! The simulated analyzer uses the spectrograph row at the time cursor.
use super::{frequency_plot, Comparison, NYQUIST_HZ};
use crate::history::History;
use audio_toolkit_plots::{frequency_x, Spectrum};
use audio_toolkit_ui::theme::THEME;
use gpui::IntoElement;
use std::rc::Rc;

pub(crate) fn rta_plot(data: Rc<Comparison>, history: &History, banding: u8) -> impl IntoElement {
    frequency_plot(&data).spectrum(Spectrum {
        levels: bands(history.spectrum(), banding),
        min_db: -90.,
        max_db: -18.,
        color: THEME.colors.signal,
    })
}

fn bands(row: &[f32], banding: u8) -> Vec<Option<f32>> {
    // The prototype fits ten octaves between the inset 20 Hz and 20 kHz grid lines.
    let span = frequency_x(20_000.) - frequency_x(20.);
    let count = (10. * f32::from(banding) / span).round() as usize;
    let end = (frequency_x(NYQUIST_HZ) * row.len() as f32).ceil() as usize;
    (0..count)
        .map(|i| {
            let start = i * row.len() / count;
            let stop = ((i + 1) * row.len() / count).min(end);
            let bins = row.get(start..stop)?;
            // Match the prototype's visual average of log levels.
            (!bins.is_empty()).then(|| bins.iter().sum::<f32>() / bins.len() as f32)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rta_tracks_the_spectrograph_time_cursor() {
        // Scrolling 10 s back puts the cursor at the midpoint of the 10 s window.
        let mut history = History::new();
        for (back, age, expected) in [(0., 0., -67.190), (10., 15., -65.664)] {
            history.back = back;
            assert_eq!(history.age(), age);
            let bands = bands(history.spectrum(), 12);
            let index = (frequency_x(1600.) * bands.len() as f32) as usize;
            assert!((bands[index].unwrap() - expected).abs() < 0.01);
        }
    }

    #[test]
    fn partial_last_band_excludes_bins_beyond_nyquist() {
        let mut row = [-60.; 900];
        row[886..].fill(f32::NAN);
        for (banding, expected) in [(3, 33), (6, 65), (12, 130)] {
            let bands = bands(&row, banding);
            assert_eq!(bands.len(), expected);
            assert_eq!(
                bands.iter().flatten().count(),
                (886 * expected).div_ceil(row.len())
            );
            assert!(bands.iter().flatten().all(|&db| db == -60.));
        }
    }
}
