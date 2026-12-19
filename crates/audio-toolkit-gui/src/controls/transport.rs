use super::meter::Meter;
use crate::AudioToolkitApp;
use gpui::Context;
use std::{rc::Rc, time::Duration};

pub(crate) const MIN_LEVEL: i32 = -48;
pub(crate) const MAX_LEVEL: i32 = -6;
const TICK_MS: u64 = 100;
const STEP: f32 = TICK_MS as f32 / 1000.;

pub(crate) struct Transport {
    pub generated: bool,
    pub paused: bool,
    pub level: i32,
    pub fade: f32,
    pub mic: Meter,
    pub reference: Meter,
    time: f32,
}

impl Default for Transport {
    fn default() -> Self {
        let mut transport = Self {
            generated: true,
            paused: false,
            level: -18,
            fade: 1.,
            mic: Meter::default(),
            reference: Meter::default(),
            time: 0.,
        };
        transport.measure(0.);
        transport
    }
}

impl Transport {
    pub fn stopped(&self) -> bool {
        self.paused || !self.generated
    }

    pub fn status(&self) -> &'static str {
        if !self.generated {
            "○ Hold"
        } else if self.paused {
            "Ⅱ Paused"
        } else {
            "● Live"
        }
    }

    pub fn toggle_generator(&mut self) {
        self.generated = !self.generated;
        self.fade = if self.generated { 0. } else { 1. };
        self.measure(0.);
    }

    pub fn set_level(&mut self, level: i32) {
        self.level = level.clamp(MIN_LEVEL, MAX_LEVEL);
        self.measure(0.);
    }

    fn tick(&mut self) {
        if !self.stopped() {
            self.time += STEP;
        }
        self.fade = (self.fade + STEP).min(1.);
        self.measure(STEP);
    }

    // Match the prototype's deterministic simulated mic and loopback. The one-second
    // restart fade can finish while the plots and demo clock are paused.
    fn measure(&mut self, elapsed: f32) {
        let gain = if self.generated {
            self.level as f32 + 20. * self.fade.max(0.001).log10()
        } else {
            f32::NEG_INFINITY
        };
        self.mic
            .update(gain - 2. + 2. * (4. * self.time).sin(), elapsed);
        self.reference.update(
            gain + 1.5 + (5. * self.time).sin() + 4.5 * (2. * self.time).sin().max(0.).powi(16),
            elapsed,
        );
    }
}

impl AudioToolkitApp {
    pub(crate) fn toggle_pause(&mut self, cx: &mut Context<Self>) {
        if self.transport.generated {
            self.transport.paused = !self.transport.paused;
            cx.notify();
        }
    }

    pub(crate) fn start_demo(cx: &mut Context<Self>) {
        let executor = cx.background_executor().clone();
        cx.spawn(async move |this, cx| loop {
            executor.timer(Duration::from_millis(TICK_MS)).await;
            if this.update(cx, Self::advance_demo).is_err() {
                break;
            }
        })
        .detach();
    }

    fn advance_demo(&mut self, cx: &mut Context<Self>) {
        if !self.transport.stopped() {
            self.history.advance(STEP);
            Rc::make_mut(&mut self.comparison).advance(STEP);
        } else if self.transport.fade == 1. {
            return;
        }
        self.transport.tick();
        cx.notify();
    }
}
