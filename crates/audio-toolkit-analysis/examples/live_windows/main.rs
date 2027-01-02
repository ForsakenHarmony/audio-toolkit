//! Reproduce docs/live-windows.md. All positions are exclusive frame ends.
#[path = "../../../audio-toolkit-measurement/tests/common/live.rs"]
mod live;
mod windows;

use std::{f64::consts::TAU, hint::black_box};

use live::{noise, record, Pair, RATE, SEED};
use rustfft::{num_complex::Complex64 as C, FftPlanner};
use windows::{Grid, Window};

const FAST: usize = RATE / 100;
const SLOW: usize = RATE / 25;
const STEP: usize = 2 * RATE + 1;
const IMPULSE: usize = 3 * RATE;
const IR_HOP: usize = RATE / 10;

fn feed(seed: u32) -> Vec<f32> {
    noise(seed).take(4 * RATE).map(|x| x * 0.25).collect()
}

fn path(seed: u32, delay: usize) -> Pair {
    record(feed(seed), &[(delay, 1.)], |_| 1., 0., 0.)
}

// Peaking EQ, +9 dB at 60 Hz, Q = 12.
fn bass() -> Pair {
    let mut pair = path(SEED, 0);
    let omega = TAU * 60. / RATE as f64;
    let a = 10_f64.powf(9. / 40.);
    let alpha = omega.sin() / 24.;
    let (mut s1, mut s2) = (0., 0.);
    for sample in &mut pair.microphone {
        let x = f64::from(*sample);
        let y = ((1. + alpha * a) * x + s1) / (1. + alpha / a);
        s1 = 2. * omega.cos() * (y - x) + s2;
        s2 = (1. - alpha * a) * x - (1. - alpha / a) * y;
        *sample = y as f32;
    }
    pair
}

fn estimate(grid: &mut Grid, pair: &Pair, hop: usize) -> Vec<C> {
    let mut sums = vec![(C::default(), 0.); grid.frequencies().len()];
    for end in (2 * RATE..=4 * RATE).step_by(hop) {
        let x = grid.transform(&pair.reference, end);
        let y = grid.transform(&pair.microphone, end);
        for ((cross, power), (x, y)) in sums.iter_mut().zip(x.into_iter().zip(y)) {
            *cross += x.conj() * y;
            *power += x.norm_sqr();
        }
    }
    sums.into_iter()
        .map(|(cross, power)| cross / power)
        .collect()
}

fn db(z: C) -> f64 {
    20. * z.norm().log10()
}

fn stationary(grid: &mut Grid, hop: usize) {
    let hz = grid.frequencies();
    let response = estimate(grid, &bass(), hop);
    let peak = hz
        .iter()
        .zip(response)
        .filter(|(f, _)| (40.0..=80.).contains(*f))
        .map(|(f, z)| (f, db(z)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap();
    println!("peak {peak:?}");

    for ms in [1, 17] {
        let response = estimate(grid, &path(SEED, ms * RATE / 1000), hop);
        let errors: Vec<_> = hz
            .iter()
            .zip(&response)
            .map(|(&f, &z)| {
                (z * C::from_polar(1., TAU * f * ms as f64 / 1000.))
                    .arg()
                    .to_degrees()
            })
            .collect();
        let band: Vec<_> = hz
            .iter()
            .enumerate()
            .filter(|(_, f)| (4000.0..=20000.).contains(*f))
            .map(|(i, _)| i)
            .collect();
        let rms = (band.iter().map(|&i| errors[i].powi(2)).sum::<f64>() / band.len() as f64).sqrt();
        let mean = band.iter().map(|&i| db(response[i])).sum::<f64>() / band.len() as f64;
        println!("{ms} ms: treble RMS {rms:.4} deg, mean {mean:.4} dB");
        for edge in [200., 1000., 4000.] {
            let i = hz.partition_point(|&f| f < edge);
            println!(
                "{edge}: {:?} Hz, {:?} deg, {:?} dB",
                &hz[i - 1..=i],
                &errors[i - 1..=i],
                response[i - 1..=i]
                    .iter()
                    .copied()
                    .map(db)
                    .collect::<Vec<_>>()
            );
        }
    }
}

fn nearest(hz: &[f64], target: f64) -> usize {
    (0..hz.len())
        .min_by(|&a, &b| (hz[a] - target).abs().total_cmp(&(hz[b] - target).abs()))
        .unwrap()
}

fn step(grid: &mut Grid, hop: usize) {
    let pair = record(
        feed(SEED),
        &[(0, 1.)],
        |i| if i < STEP { 1. } else { 0.5 },
        0.,
        0.,
    );
    let hz = grid.frequencies();
    let bins = [60., 6000.].map(|target| nearest(&hz, target));
    let mut settled = [2 * RATE + hop; 2];
    for end in (2 * RATE + hop..=3 * RATE + hop).step_by(hop) {
        let x = grid.transform(&pair.reference, end);
        let y = grid.transform(&pair.microphone, end);
        for (next, i) in settled.iter_mut().zip(bins) {
            if db(2. * y[i] / x[i]).abs() > 0.5 {
                *next = end + hop;
            }
        }
    }
    println!(
        "hop {hop}, {:?} Hz, settled after {:?} frames",
        bins.map(|i| hz[i]),
        settled.map(|end| end - STEP)
    );
}

// A unit pulse reaches half amplitude in the middle half of a periodic Hann.
// Count in frames to include both endpoints without floating point roundoff.
fn transients(n: usize, hop: usize) {
    let misses = (0..hop)
        .filter(|offset| {
            !(hop..=offset + n).step_by(hop).any(|end| {
                let i = offset + n - end;
                (n / 4..=3 * n / 4).contains(&i)
            })
        })
        .count();
    println!("window {n}, hop {hop}: {misses} missed");
}

// Put a half-millisecond burst just after a completed observation.
fn burst(grid: &mut Grid, hop: usize) {
    let mut samples = vec![0.; 4 * RATE];
    for (i, sample) in samples[STEP..STEP + 24].iter_mut().enumerate() {
        *sample = (TAU * i as f64 / 8.).cos() as f32;
    }
    let hz = grid.frequencies();
    let bin = nearest(&hz, 6000.);
    let peak = (2 * RATE + hop..=3 * RATE + hop)
        .step_by(hop)
        .map(|end| grid.transform(&samples, end)[bin].norm())
        .fold(0., f64::max);
    println!("6 kHz burst peak {peak:.4}");
}

fn impulse(
    pair: &Pair,
    window: &mut Window,
    inverse: &dyn rustfft::Fft<f64>,
    end: usize,
) -> Vec<C> {
    let mut h = window.transform(&pair.reference, end).to_vec();
    let y = window.transform(&pair.microphone, end);
    for (x, &y) in h.iter_mut().zip(y) {
        *x = y / *x / IMPULSE as f64;
    }
    inverse.process(&mut h);
    h
}

fn benchmark(name: &str, count: usize, hop: usize) {
    assert!(matches!(count, 1 | 3));
    if name == "impulse" {
        assert_eq!(hop, IR_HOP);
    } else {
        assert!(matches!(hop, FAST | SLOW));
    }
    let pairs: Vec<_> = (0..count)
        .map(|i| path(SEED + i as u32, (i + 1) * 48))
        .collect();
    if name == "impulse" {
        let mut window = Window::new(IMPULSE, 0..IMPULSE);
        let inverse = FftPlanner::new().plan_fft_inverse(IMPULSE);
        for end in (IMPULSE + hop..=4 * RATE).step_by(hop) {
            for pair in &pairs {
                black_box(impulse(pair, &mut window, inverse.as_ref(), end));
            }
        }
    } else {
        let mut grid = Grid::new(name);
        for end in (IMPULSE + hop..=4 * RATE).step_by(hop) {
            for pair in &pairs {
                let x = grid.transform(&pair.reference, end);
                let mut y = grid.transform(&pair.microphone, end);
                for (y, x) in y.iter_mut().zip(x) {
                    *y /= x;
                }
                black_box(y);
            }
        }
    }
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if let [name, count, hop] = &args[..] {
        return benchmark(name, count.parse().unwrap(), hop.parse().unwrap());
    }
    assert!(args.is_empty(), "expected METHOD PAIRS HOP or no arguments");

    for name in ["long", "short", "bank", "log"] {
        let mut grid = Grid::new(name);
        println!("{name}: {} bins", grid.frequencies().len());
        for hop in [FAST, SLOW] {
            println!("hop {hop}");
            stationary(&mut grid, hop);
            step(&mut grid, hop);
            burst(&mut grid, hop);
        }
    }
    for n in [960, 2880, 9600, RATE] {
        for hop in [FAST, SLOW] {
            transients(n, hop);
        }
    }
    let mut window = Window::new(IMPULSE, 0..IMPULSE);
    let inverse = FftPlanner::new().plan_fft_inverse(IMPULSE);
    let pair = record(feed(SEED), &[(816, 1.), (1200, 0.25)], |_| 1., 0., 0.);
    for end in (IMPULSE..=4 * RATE).step_by(IR_HOP) {
        let h = impulse(&pair, &mut window, inverse.as_ref(), end);
        let peak = |range: std::ops::Range<usize>| {
            range
                .max_by(|&i, &j| h[i].norm_sqr().total_cmp(&h[j].norm_sqr()))
                .unwrap()
        };
        let direct = peak(0..IMPULSE);
        let echo = peak(direct + 1..IMPULSE);
        println!(
            "end {end}: {direct} {:.6}, {echo} {:.6}",
            h[direct].re, h[echo].re
        );
    }
}
