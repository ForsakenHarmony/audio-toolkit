//! Reproduce docs/live-windows.md. All positions are exclusive frame ends.
#[path = "../../../audio-toolkit-measurement/tests/common/live.rs"]
mod live;
mod windows;

use std::{f64::consts::TAU, hint::black_box};

use live::{noise, record, Pair, RATE, SEED};
use rustfft::{num_complex::Complex64 as C, FftPlanner};
use windows::{lengths, Grid, Window};

const RATES: [usize; 6] = [44_100, RATE, 88_200, 96_000, 176_400, 192_000];

fn feed(rate: usize, seed: u32) -> Vec<f32> {
    noise(seed).take(4 * rate).map(|x| x * 0.25).collect()
}

fn frames(rate: usize, ms: usize) -> usize {
    (ms * rate + 500) / 1000
}

// Peaking EQ, +9 dB at 60 Hz, Q = 12.
fn bass(reference: Vec<f32>, rate: usize) -> Pair {
    let mut microphone = reference.clone();
    let omega = TAU * 60. / rate as f64;
    let a = 10_f64.powf(9. / 40.);
    let alpha = omega.sin() / 24.;
    let (mut s1, mut s2) = (0., 0.);
    for sample in &mut microphone {
        let x = f64::from(*sample);
        let y = ((1. + alpha * a) * x + s1) / (1. + alpha / a);
        s1 = 2. * omega.cos() * (y - x) + s2;
        s2 = (1. - alpha * a) * x - (1. - alpha / a) * y;
        *sample = y as f32;
    }
    Pair {
        reference,
        microphone,
    }
}

fn estimate(schedule: &mut [(Grid, usize)], pair: &Pair, rate: usize) -> Vec<C> {
    let mut result = Vec::new();
    for (grid, hop) in schedule {
        let mut sums = vec![(C::default(), 0.); grid.frequencies(rate).len()];
        for end in (2 * rate..=4 * rate).step_by(*hop) {
            let x = grid.transform(&pair.reference, end);
            let y = grid.transform(&pair.microphone, end);
            for ((cross, power), (x, y)) in sums.iter_mut().zip(x.into_iter().zip(y)) {
                *cross += x.conj() * y;
                *power += x.norm_sqr();
            }
        }
        result.extend(sums.into_iter().map(|(cross, power)| cross / power));
    }
    result
}

fn db(z: C) -> f64 {
    20. * z.norm().log10()
}

fn study(name: &str, rate: usize, seed: u32, hop: usize) {
    let mut schedule = Grid::schedule(name, rate, hop);
    let hz: Vec<_> = schedule
        .iter()
        .flat_map(|(grid, _)| grid.frequencies(rate))
        .collect();
    let reference = feed(rate, seed);
    let response = estimate(&mut schedule, &bass(reference.clone(), rate), rate);
    let peak = hz
        .iter()
        .zip(response)
        .filter(|(f, _)| (40.0..=80.).contains(*f))
        .map(|(f, z)| (*f, db(z)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap();
    println!(
        "{name} rate {rate} seed {seed} hop {hop} bins {} peak {peak:?}",
        hz.len()
    );

    if name == "mixed" {
        assert!((peak.0 - 60.).abs() <= 1. && (peak.1 - 9.).abs() <= 1.5);
    }

    for ms in [1, 17] {
        let delay = frames(rate, ms);
        let pair = record(reference.clone(), &[(delay, 1.)], |_| 1., 0., 0.);
        let response = estimate(&mut schedule, &pair, rate);
        let errors: Vec<_> = hz
            .iter()
            .zip(&response)
            .map(|(&f, &z)| {
                (z * C::from_polar(1., TAU * f * delay as f64 / rate as f64))
                    .arg()
                    .to_degrees()
            })
            .collect();
        let band = hz.partition_point(|&f| f < 4000.)..hz.partition_point(|&f| f <= 20_000.);
        let rms = (errors[band.clone()].iter().map(|e| e.powi(2)).sum::<f64>() / band.len() as f64)
            .sqrt();
        let mean = response[band.clone()].iter().copied().map(db).sum::<f64>() / band.len() as f64;
        println!("{ms} ms: treble RMS {rms:.4} deg, mean {mean:.4} dB");
        let aligned = name == "mixed" && ms == 1;
        if aligned {
            assert!(rms < 1. && mean.abs() < 0.25);
        }
        for edge in [200., 1000., 4000.] {
            let i = hz.partition_point(|&f| f < edge);
            if aligned {
                for j in [i - 1, i] {
                    assert!(errors[j].abs() < 2. && db(response[j]).abs() < 0.4);
                }
            }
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

    let change = 2 * rate + 1;
    let pair = record(
        reference,
        &[(0, 1.)],
        |i| if i < change { 1. } else { 0.5 },
        0.,
        0.,
    );
    let bass = settled(&mut schedule[0], &pair, rate, 60.);
    let treble = settled(schedule.last_mut().unwrap(), &pair, rate, 6000.);
    println!("settled after {bass} {treble} frames");
    if name == "mixed" {
        assert!(bass <= rate && treble <= frames(rate, 30));
    }
}

fn nearest(hz: &[f64], target: f64) -> usize {
    (0..hz.len())
        .min_by(|&a, &b| (hz[a] - target).abs().total_cmp(&(hz[b] - target).abs()))
        .unwrap()
}

fn settled((grid, hop): &mut (Grid, usize), pair: &Pair, rate: usize, target: f64) -> usize {
    let bin = nearest(&grid.frequencies(rate), target);
    let hop = *hop;
    let mut next = 2 * rate + hop;
    for end in (next..=3 * rate + hop).step_by(hop) {
        let x = grid.transform(&pair.reference, end)[bin];
        let y = grid.transform(&pair.microphone, end)[bin];
        if db(2. * y / x).abs() > 0.5 {
            next = end + hop;
        }
    }
    next - (2 * rate + 1)
}

// A unit pulse reaches half amplitude in the middle half of a periodic Hann.
fn transients(n: usize, hop: usize) {
    let misses = (0..hop)
        .filter(|offset| {
            !(hop..=offset + n).step_by(hop).any(|end| {
                let i = offset + n - end;
                (n..=3 * n).contains(&(4 * i))
            })
        })
        .count();
    println!("window {n}, hop {hop}: {misses} missed");
    if 2 * hop <= n {
        assert_eq!(misses, 0);
    }
}

fn burst(name: &str, hop: usize) {
    let mut schedule = Grid::schedule(name, RATE, hop);
    let grid = &mut schedule.last_mut().unwrap().0;
    let change = 2 * RATE + 1;
    let mut samples = vec![0.; 4 * RATE];
    for (i, sample) in samples[change..change + 24].iter_mut().enumerate() {
        *sample = (TAU * i as f64 / 8.).cos() as f32;
    }
    let bin = nearest(&grid.frequencies(RATE), 6000.);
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
        *x = y / *x / inverse.len() as f64;
    }
    inverse.process(&mut h);
    h
}

fn arrivals(rate: usize, seed: u32) {
    let n = 3 * rate;
    let mut window = Window::new(n, 0..n);
    let inverse = FftPlanner::new().plan_fft_inverse(n);
    let taps = [(frames(rate, 17), 1.), (frames(rate, 25), 0.25)];
    let pair = record(feed(rate, seed), &taps, |_| 1., 0., 0.);
    for end in (n..=4 * rate).step_by(rate / 10) {
        let h = impulse(&pair, &mut window, inverse.as_ref(), end);
        let peak = |range: std::ops::Range<usize>| {
            range
                .max_by(|&i, &j| h[i].norm_sqr().total_cmp(&h[j].norm_sqr()))
                .unwrap()
        };
        let direct = peak(0..n / 2);
        let echo = peak(direct + 1..n / 2);
        println!(
            "end {end}: {direct} {:.6}, {echo} {:.6}",
            h[direct].re, h[echo].re
        );
        assert_eq!([direct, echo], taps.map(|t| t.0));
        assert!((h[direct].re - 1.).abs() < 0.003 && (h[echo].re - 0.25).abs() < 0.003);
    }
}

fn benchmark(name: &str, count: usize, hop: usize, rate: usize) {
    assert!(matches!(count, 1 | 3) && RATES.contains(&rate));
    let pairs: Vec<_> = (0..count)
        .map(|i| {
            record(
                feed(rate, SEED + i as u32),
                &[(frames(rate, i + 1), 1.)],
                |_| 1.,
                0.,
                0.,
            )
        })
        .collect();
    let n = 3 * rate;
    if name == "impulse" {
        assert_eq!(hop, rate / 10);
        let mut window = Window::new(n, 0..n);
        let inverse = FftPlanner::new().plan_fft_inverse(n);
        for end in (n + hop..=4 * rate).step_by(hop) {
            for pair in &pairs {
                black_box(impulse(pair, &mut window, inverse.as_ref(), end));
            }
        }
    } else {
        assert!([rate / 100, rate / 25].contains(&hop));
        let mut schedule = Grid::schedule(name, rate, hop);
        for end in (n + hop..=4 * rate).step_by(hop) {
            for (grid, cadence) in &mut schedule {
                if !end.is_multiple_of(*cadence) {
                    continue;
                }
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
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if let [name, count, hop, rate] = &args[..] {
        return benchmark(
            name,
            count.parse().unwrap(),
            hop.parse().unwrap(),
            rate.parse().unwrap(),
        );
    }
    if args == ["rates"] {
        for rate in RATES {
            for seed in [7, SEED, 99] {
                study("mixed", rate, seed, rate / 100);
                arrivals(rate, seed);
            }
        }
        return;
    }
    assert!(
        args.is_empty(),
        "expected rates, METHOD PAIRS HOP RATE or no arguments"
    );
    for name in ["long", "short", "bank", "log"] {
        for hop in [RATE / 100, RATE / 25] {
            study(name, RATE, SEED, hop);
            burst(name, hop);
        }
    }
    for n in lengths(RATE) {
        for hop in [RATE / 100, RATE / 25] {
            transients(n, hop);
        }
    }
    arrivals(RATE, SEED);
}
