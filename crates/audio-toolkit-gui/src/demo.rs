//! Deterministic demo responses, independent of audio devices or project files.
use crate::comparison::Reading;
use std::borrow::Cow;

#[derive(Clone)]
pub(crate) struct Trace {
    pub name: Cow<'static, str>,
    pub source: Cow<'static, str>,
    pub color: u32,
    pub angle: f32,
    pub arrival: f32,
    pub delay: f32,
    pub input: u8,
    pub time: f32,
}

const fn off_axis(name: &'static str, source: &'static str, color: u32, angle: f32) -> Trace {
    Trace {
        name: Cow::Borrowed(name),
        source: Cow::Borrowed(source),
        color,
        angle,
        arrival: 2.94 + angle * 0.002,
        delay: 2.94,
        input: 1,
        time: 0.,
    }
}

pub(crate) static TRACES: [Trace; 11] = [
    Trace {
        name: Cow::Borrowed("Mic 1 · Live"),
        source: Cow::Borrowed("Live input"),
        color: 0x70d6e5,
        angle: 0.,
        arrival: 2.94,
        delay: 2.90,
        input: 1,
        time: 0.,
    },
    off_axis("0° On-axis", "C001", 0xffe2ef, 0.),
    off_axis("15° Off-axis", "C002", 0xffb9e2, 15.),
    off_axis("30° Off-axis", "C003", 0xf290dc, 30.),
    off_axis("45° Off-axis", "C004", 0xdb82fa, 45.),
    off_axis("60° Off-axis", "C005", 0xb099ff, 60.),
    off_axis("75° Off-axis", "C006", 0x8d99ff, 75.),
    off_axis("90° Off-axis", "C007", 0x678fff, 90.),
    Trace {
        name: Cow::Borrowed("Front row"),
        source: Cow::Borrowed("C08"),
        color: 0xf6c970,
        angle: 10.,
        arrival: 7.,
        delay: 6.96,
        input: 3,
        time: 0.,
    },
    Trace {
        name: Cow::Borrowed("Center"),
        source: Cow::Borrowed("C09"),
        color: 0x85d49e,
        angle: 23.,
        arrival: 11.,
        delay: 10.96,
        input: 3,
        time: 0.,
    },
    Trace {
        name: Cow::Borrowed("Rear fill"),
        source: Cow::Borrowed("C010"),
        color: 0xfa8f9b,
        angle: 36.,
        arrival: 15.,
        delay: 14.96,
        input: 3,
        time: 0.,
    },
];

impl Trace {
    pub fn select_input(&mut self, input: u8) {
        (self.angle, self.arrival) = match input {
            1 => (0., 2.94),
            2 => (30., 3.04),
            3 => (15., 7.65),
            _ => return,
        };
        self.input = input;
        self.name = format!("Mic {input} · Live").into();
    }

    pub fn snapshot(&self, take: usize) -> Self {
        const COLORS: [u32; 5] = [0x91b6ff, 0xde91d5, 0xc6da73, 0x60bdac, 0xe9a079];
        Self {
            name: format!("Mic {} · Take {take}", self.input).into(),
            source: format!("C{:03}", take + TRACES.len() - 1).into(),
            color: COLORS[(take - 1) % COLORS.len()],
            ..self.clone()
        }
    }
}

// The prototype's display settings apply to all visible traces, including frozen takes.
pub(crate) fn response(trace: &Trace, hz: f32, wrap: f32, averages: u8, smoothing: f32) -> Reading {
    let noise_scale = f32::from(averages).sqrt();
    let u = (hz / 20.).log10() / 3.;
    let a = trace.angle / 30.;
    let bell =
        |center: f32, width: f32| (-((u - (center / 20.).log10() / 3.) / width).powi(2)).exp();
    let db = -10. * (1. + (49. / hz).powi(7)).log10() + 2.5 * bell(69., 0.035)
        - 4. * bell(134., 0.024)
        + 1.85 * bell(235., 0.034)
        - 2.6 * bell(524., 0.019)
        + 2. * bell(1100., 0.04)
        - 3.4 * bell(2270., 0.023)
        + 2.5 * bell(4700., 0.031)
        - 4.5 * (hz / 20000.).powi(3)
        - a * (0.28 + 3. * bell(3300., 0.05) + 6. * (hz / 16000.).powf(0.93))
        + 1.15 * (52. * u + a).sin()
        + 0.65 * (118. * u + a).cos()
        + smoothing
            * (0.77 * (255. * u + a).sin() + 0.51 * (535. * u).sin() + 0.37 * (925. * u + a).cos())
        + 0.48 * (765. * u + trace.time * 3.).sin() / noise_scale;
    let deg = 145.
        - 590. * u
        - 113. * ((u - 0.35) * 15.).atan()
        - 0.36 * hz * (trace.arrival - trace.delay)
        + 15. * (51. * u).sin()
        + 8. * (95. * u + trace.angle / 15.).sin()
        + smoothing * 6. * (281. * u).cos();
    let variation = (229. * u).sin()
        + 0.72 * (463. * u + trace.time).cos()
        + 0.56 * (995. * u - 0.7 * trace.time).sin();
    let dip = 0.683 + trace.angle * 0.00045;
    let coherence = 0.982
        - 0.35 * (-u * 16.).exp()
        - 0.23 * u.powi(16)
        - 0.29 * (-((u - dip) / 0.016).powi(2)).exp()
        - (0.006 + 0.045 * (0.5 + 0.5 * (49. * u).cos()).powi(2)) * variation.powi(2) / noise_scale;
    Reading {
        db,
        phase: (deg + wrap).rem_euclid(360.) - wrap,
        coherence: coherence.clamp(0., 1.),
    }
}

fn pulse(t: f32) -> f32 {
    let ringing = (20. * t).cos() * (if t < 0. { 27. * t } else { -2. * t }).exp();
    if t > 0. {
        ringing + 0.16 * (47. * t).sin() * (-0.54 * t).exp()
    } else {
        ringing
    }
}

/// A simulated impulse with two angle-dependent reflections and a small noise floor.
pub(crate) fn impulse(angle_degrees: f32, t: f32) -> f32 {
    let angle = angle_degrees / 90.;
    let echoes = 0.24 * pulse(t - 2.7 - angle) - 0.14 * pulse(t - 5.3 + angle);
    (1. - 0.22 * angle) * (0.95 * pulse(t) + echoes + 0.01 * (t * 181.).sin())
}
