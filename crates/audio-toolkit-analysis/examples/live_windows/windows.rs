use std::{f64::consts::TAU, ops::Range, sync::Arc};

use rustfft::{num_complex::Complex64 as C, Fft, FftPlanner};

use super::RATE;

fn hann(i: usize, n: usize) -> f64 {
    0.5 - 0.5 * (TAU * i as f64 / n as f64).cos()
}

pub struct Window {
    n: usize,
    bins: Range<usize>,
    fft: Arc<dyn Fft<f64>>,
    weights: Vec<f64>,
    buffer: Vec<C>,
    scratch: Vec<C>,
}

impl Window {
    pub fn new(n: usize, bins: Range<usize>) -> Self {
        let fft = FftPlanner::new().plan_fft_forward(n);
        Self {
            n,
            bins,
            weights: (0..n).map(|i| hann(i, n)).collect(),
            buffer: vec![C::default(); n],
            scratch: vec![C::default(); fft.get_inplace_scratch_len()],
            fft,
        }
    }

    pub fn transform(&mut self, input: &[f32], end: usize) -> &[C] {
        for ((z, w), x) in self
            .buffer
            .iter_mut()
            .zip(&self.weights)
            .zip(&input[end - self.n..end])
        {
            *z = C::new(w * f64::from(*x), 0.);
        }
        self.fft
            .process_with_scratch(&mut self.buffer, &mut self.scratch);
        &self.buffer[self.bins.clone()]
    }
}

pub struct Point {
    hz: f64,
    kernel: Vec<C>,
}

impl Point {
    fn new(hz: f64) -> Self {
        let n = (48. * RATE as f64 / hz)
            .round()
            .clamp((RATE / 50) as f64, RATE as f64) as usize;
        let omega = -TAU * hz / RATE as f64;
        let kernel = (0..n)
            .map(|i| C::from_polar(hann(i, n), omega * i as f64))
            .collect();
        Self { hz, kernel }
    }

    fn transform(&self, input: &[f32], end: usize) -> C {
        let samples = &input[end - self.kernel.len()..end];
        self.kernel
            .iter()
            .zip(samples)
            .map(|(z, x)| z * f64::from(*x))
            .sum()
    }
}

pub enum Grid {
    Fft(Vec<Window>),
    Log(Vec<Point>),
}

impl Grid {
    pub fn new(name: &str) -> Self {
        match name {
            "long" => Self::Fft(vec![Window::new(RATE, 0..RATE / 2 + 1)]),
            "short" => Self::Fft(vec![Window::new(960, 0..481)]),
            "bank" => Self::Fft(vec![
                Window::new(RATE, 0..200),
                Window::new(9600, 40..200),
                Window::new(2880, 60..240),
                Window::new(960, 80..481),
            ]),
            "log" => Self::Log(
                (0..)
                    .map(|i| 20. * 2_f64.powf(i as f64 / 24.))
                    .take_while(|&hz| hz <= 20_000.)
                    .map(Point::new)
                    .collect(),
            ),
            _ => panic!("unknown grid {name}"),
        }
    }

    pub fn frequencies(&self) -> Vec<f64> {
        match self {
            Self::Fft(windows) => windows
                .iter()
                .flat_map(|w| w.bins.clone().map(|k| (k * RATE) as f64 / w.n as f64))
                .collect(),
            Self::Log(points) => points.iter().map(|p| p.hz).collect(),
        }
    }

    pub fn transform(&mut self, input: &[f32], end: usize) -> Vec<C> {
        match self {
            Self::Fft(windows) => windows
                .iter_mut()
                .flat_map(|w| w.transform(input, end).iter().copied())
                .collect(),
            Self::Log(points) => points.iter().map(|p| p.transform(input, end)).collect(),
        }
    }
}
