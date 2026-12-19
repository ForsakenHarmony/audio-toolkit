//! Shared comparison state. Frequencies are stored in Hz, independent of the plot width.
mod colors;
mod selection;
use crate::demo::{self, TraceSource, TRACES};
use selection::Selection;
use std::rc::Rc;

pub(crate) const RELATIVE_IMPULSE_MS: std::ops::Range<f32> = -1.5..7.5;
pub(crate) const NYQUIST_HZ: f32 = 24_000.;
pub(crate) const COHERENCE_LIMIT: f32 = 0.8;
pub(crate) use audio_toolkit_plots::{format_hz, frequency_at, frequency_x};

pub(crate) fn signed(n: f32, places: usize) -> String {
    format!("{n:+.places$}").replace('-', "−")
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Reading {
    pub db: f32,
    pub phase: f32,
    pub coherence: f32,
}

impl Reading {
    pub fn low(self) -> bool {
        self.coherence < COHERENCE_LIMIT
    }

    pub fn difference(self, a: Self) -> Self {
        Self {
            db: self.db - a.db,
            phase: (self.phase - a.phase + 180.).rem_euclid(360.) - 180.,
            coherence: self.coherence.min(a.coherence),
        }
    }
}

#[derive(Clone)]
struct SavedTake {
    trace: demo::Trace,
    color: u32,
}

#[derive(Clone)]
pub(crate) struct Comparison {
    live: demo::Trace,
    saved: Rc<Vec<SavedTake>>,
    selection: Selection,
    pub cursor_hz: f32,
    pub pinned: bool,
    pub display: DisplaySettings,
}

/// Display settings are shared by all layouts and apply to frozen takes as well.
#[derive(Clone)]
pub(crate) struct DisplaySettings {
    pub coherence_overlay: bool,
    pub minor_grid: bool,
    pub averages: u8,
    pub smoothing: f32,
}

impl Default for Comparison {
    fn default() -> Self {
        Self {
            live: TRACES[0].clone(),
            saved: Rc::default(),
            selection: Selection::pair(0, 3),
            cursor_hz: 1600.,
            pinned: true,
            display: DisplaySettings::default(),
        }
    }
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self {
            coherence_overlay: false,
            minor_grid: true,
            averages: 4,
            smoothing: 0.6,
        }
    }
}

impl Comparison {
    pub fn a(&self) -> usize {
        self.selection.a
    }

    pub fn b(&self) -> Option<usize> {
        self.selection.b
    }

    pub fn visible(&self) -> impl Iterator<Item = usize> + '_ {
        self.selection.visible()
    }

    pub fn trace(&self, id: usize) -> &demo::Trace {
        match TraceSource::from(id) {
            TraceSource::Live => &self.live,
            TraceSource::Seeded(row) => &TRACES[row],
            TraceSource::Take(index) => &self.saved[index].trace,
        }
    }

    pub fn saved_ids(&self) -> std::ops::Range<usize> {
        TRACES.len()..TRACES.len() + self.saved.len()
    }

    pub fn capture(&mut self) {
        let take = SavedTake {
            trace: self.live.snapshot(self.saved.len() + 1),
            color: self.next_take_color(),
        };
        let id = self.saved_ids().end;
        Rc::make_mut(&mut self.saved).push(take);
        self.choose(id, false);
    }

    pub fn advance(&mut self, seconds: f32) {
        self.live.time += seconds;
    }

    pub fn set_input(&mut self, input: u8) {
        self.live.select_input(input);
        self.choose(0, false);
    }

    pub fn set_delay(&mut self, ms: f32) {
        if ms.is_finite() {
            self.live.delay = (ms.clamp(0., 25.) * 100.).round() / 100.;
        }
    }

    /// Keep both impulse peaks on screen if a delay or selection changes.
    pub fn impulse_duration(&self, requested: Option<u8>) -> Option<u8> {
        let mut pair = [Some(self.a()), self.b()]
            .into_iter()
            .flatten()
            .map(|id| self.trace(id));
        if pair.clone().all(|t| match requested {
            None => RELATIVE_IMPULSE_MS.contains(&(t.arrival - t.delay)),
            Some(ms) => t.arrival < f32::from(ms),
        }) {
            return requested;
        }
        Some(if pair.any(|t| t.arrival >= 12.) {
            24
        } else {
            12
        })
    }

    pub fn reading(&self, id: usize, hz: f32) -> Option<Reading> {
        self.reading_wrapped(id, hz, 180.)
    }

    pub fn reading_wrapped(&self, id: usize, hz: f32, wrap: f32) -> Option<Reading> {
        (hz > 0. && hz <= NYQUIST_HZ).then(|| {
            demo::response(
                self.trace(id),
                hz,
                wrap,
                self.display.averages,
                self.display.smoothing,
            )
        })
    }

    pub fn current(&self, id: usize) -> Option<Reading> {
        self.reading(id, self.cursor_hz)
    }

    pub fn choose(&mut self, id: usize, as_b: bool) {
        self.selection.choose(id, as_b);
    }

    pub fn toggle(&mut self, id: usize) {
        self.selection.toggle(id);
    }

    pub fn solo(&mut self) {
        self.selection.solo();
    }

    pub fn live_only(&mut self) {
        self.selection.live_only();
    }

    pub fn show_all(&mut self) {
        self.selection.show_all(self.saved_ids().end);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saved_takes_keep_their_source_and_response_when_live_changes() {
        let mut c = Comparison::default();
        c.set_input(2);
        c.set_delay(3.043);
        c.advance(0.5);
        let frozen = c.current(0).unwrap();
        c.capture();
        let take = c.a();
        assert_eq!(c.trace(take).source, "C011");
        assert_eq!(c.trace(take).name, "Mic 2 · Take 1");
        c.advance(0.8);
        c.set_input(3);
        c.set_delay(7.65);
        c.capture();
        assert_ne!(take, c.a());
        assert_eq!(c.trace(take).delay, 3.04);
        assert_eq!(c.trace(take).input, 2);
        assert_eq!(c.current(take).unwrap().db, frozen.db);
        assert_eq!(c.current(take).unwrap().phase, frozen.phase);
        c.live_only();
        assert_eq!(c.visible().count(), 1);
        c.show_all();
        assert_eq!(c.visible().count(), TRACES.len() + 2);
    }

    #[test]
    fn controls_change_readings_and_keep_impulse_peaks_visible() {
        let mut c = Comparison::default();
        let initial = c.current(0).unwrap();
        c.display.averages = 1;
        assert_ne!(initial.coherence, c.current(0).unwrap().coherence);
        c.display.smoothing = 0.25;
        assert_ne!(initial.phase, c.current(0).unwrap().phase);
        c.set_delay(30.);
        assert_eq!(c.trace(0).delay, 25.);
        assert_eq!(c.impulse_duration(None), Some(12));
        c.set_delay(2.94);
        assert_eq!(c.impulse_duration(None), None);

        c.choose(10, true);
        assert_eq!(c.impulse_duration(Some(6)), Some(24));
    }

    #[test]
    fn swapping_and_hiding_preserve_distinct_visible_roles() {
        let mut c = Comparison::default();
        c.choose(4, true);
        c.choose(4, false);
        assert_eq!(c.visible().collect::<Vec<_>>(), [4, 0, 3]);
        c.toggle(0);
        assert_eq!(c.b(), Some(3));
        c.toggle(4);
        c.toggle(3);
        assert_eq!(c.visible().collect::<Vec<_>>(), [3]);
        assert_eq!(c.b(), None);
        c.choose(3, true);
        assert_eq!(c.b(), None);
    }

    #[test]
    fn readings_match_html_reference_at_1600_hz() {
        let c = Comparison::default();
        let a = c.current(c.a()).unwrap();
        let b = c.current(c.b().unwrap()).unwrap();
        assert!((a.db - 1.62989).abs() < 0.001);
        assert!((b.db - 0.26636).abs() < 0.001);
        assert!((b.difference(a).phase + 11.47342).abs() < 0.001);
        assert_eq!(b.difference(a).db, -a.difference(b).db);
        assert!(c.reading(0, 2240.).unwrap().low());
    }

    #[test]
    fn cursor_extends_into_both_margins_without_inventing_data() {
        let c = Comparison::default();
        assert!(c.reading(0, frequency_at(0.)).is_some());
        assert!(c.reading(0, NYQUIST_HZ).is_some());
        assert!(c.reading(0, frequency_at(1.)).is_none());
    }
}
