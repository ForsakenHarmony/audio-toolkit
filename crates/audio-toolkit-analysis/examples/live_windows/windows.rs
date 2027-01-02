use std::{f64::consts::TAU, ops::Range, sync::Arc};

use rustfft::{num_complex::Complex64 as C, Fft, FftPlanner};

pub fn lengths(rate: usize) -> [usize; 4] {
    [rate, rate / 5, 3 * rate / 50, rate / 50]
}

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
    fn new(hz: f64, rate: usize) -> Self {
        let n = (48. * rate as f64 / hz)
            .round()
            .clamp((rate / 50) as f64, rate as f64) as usize;
        let omega = -TAU * hz / rate as f64;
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
    pub fn schedule(name: &str, rate: usize, hop: usize) -> Vec<(Self, usize)> {
        let [long, mid, high, short] = lengths(rate);
        let grid = match name {
            "long" => Self::Fft(vec![Window::new(long, 0..long / 2 + 1)]),
            "short" => Self::Fft(vec![Window::new(short, 0..short / 2 + 1)]),
            "bank" | "mixed" => {
                let mut windows = vec![
                    Window::new(long, 0..200),
                    Window::new(mid, 40..200),
                    Window::new(high, 60..240),
                    Window::new(short, 80..short / 2 + 1),
                ];
                if name == "mixed" {
                    assert_eq!(hop, rate / 100);
                    let upper = windows.split_off(1);
                    return vec![(Self::Fft(windows), rate / 25), (Self::Fft(upper), hop)];
                }
                Self::Fft(windows)
            }
            "log" => Self::Log(
                (0..)
                    .map(|i| 20. * 2_f64.powf(i as f64 / 24.))
                    .take_while(|&hz| hz <= 20_000.)
                    .map(|hz| Point::new(hz, rate))
                    .collect(),
            ),
            _ => panic!("unknown grid {name}"),
        };
        vec![(grid, hop)]
    }

    pub fn frequencies(&self, rate: usize) -> Vec<f64> {
        match self {
            Self::Fft(windows) => windows
                .iter()
                .flat_map(|w| w.bins.clone().map(|k| (k * rate) as f64 / w.n as f64))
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
