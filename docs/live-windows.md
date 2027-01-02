# Analysis windows for live tuning

Use four full-rate FFTs every 10 ms for [live tuning](https://github.com/ForsakenHarmony/audio-toolkit/issues/140). A 1 s bass window recovered a 9 dB peak at 60 Hz within 0.35 dB. A 20 ms treble window followed a gain change at 6 kHz in 20 ms. At 48 kHz the bank took 357 ms of CPU time per second for three pairs. The separate window per frequency took 1,546 ms.

**Align the reference first.** A residual delay of 17 ms made the short treble windows unusable. Offer a single long FFT for inspecting unaligned paths or narrow peaks above the bass range. Compute the impulse independently, even when hidden. These are recommendations for [#150](https://github.com/ForsakenHarmony/audio-toolkit/issues/150). The experiment leaves estimator and averaging choices to [#142](https://github.com/ForsakenHarmony/audio-toolkit/issues/142) and [#141](https://github.com/ForsakenHarmony/audio-toolkit/issues/141).

## Frequency grid

Use the same periodic Hann on both inputs, with weight `0.5 − 0.5 cos(2πi/N)` at index `0 ≤ i < N`. Take one FFT per channel per row without padding or resampling. At each boundary the upper band owns the first bin. Include Nyquist once. Overlap is `1 − hop/N` for hops up to N.

| Frequency in Hz | Window | FFT indices, inclusive | Spacing | Overlap at 10 ms | Overlap at 40 ms |
| --- | ---: | --- | ---: | ---: | ---: |
| 0 to below 200 | 1 s | 0 to 199 | 1 Hz | 99% | 96% |
| 200 to below 1,000 | 200 ms | 40 to 199 | 5 Hz | 95% | 80% |
| 1,000 to below 4,000 | 60 ms | 60 to 239 | 16⅔ Hz | 83⅓% | 33⅓% |
| 4,000 through Nyquist | 20 ms | 80 to N/2 | 50 Hz | 50% | 20 ms gap |

The cuts give at least 40 cycles at the start of each shorter band. Spacing describes the sampling grid. The Hann response to a sinusoid has its first zeros two spacings on either side. Two adjacent bins need not resolve two peaks.

Keep each native frequency `k × rate/N`, its complex estimate, validity and window identity. Preserve weak or missing bins as gaps. Keep the aligned recordings for calibration and new analyses. Apply calibration at native frequencies before display smoothing. Derive phase and exports from the native data. Do not interpolate across cuts or use the stitched grid for an inverse FFT.

### Alternatives

- [Smaart MTW](https://support.rationalacoustics.com/support/solutions/articles/150000184610-what-is-mtw-multi-time-window-) uses smaller FFTs at progressively lower sample rates for roughly 1 Hz bass spacing. Our bank uses longer transforms at the original rate to avoid decimation filters and their timing corrections.
- [Open Sound Meter LTW](https://opensoundmeter.com/static/manuals/v1.5.pdf#page=27) describes individual windows at 24 frequencies per octave. We evaluated direct complex sums at `20 × 2^(j/24)` Hz for integers j starting at zero through 20 kHz. Each kernel holds 48 cycles rounded to the nearest frame, limited to 20 ms through 1 s. The grid has 240 points, with about 1.76 Hz between neighbors near 60 Hz. At 60 Hz the window spans about 800 ms. Above 2.4 kHz it stays at 20 ms. At a 10 ms hop the overlap ranges from 99% to 50%. At 40 ms it falls from 96% to a 20 ms gap. The grid avoids hard band cuts but loses high-frequency samples and requires more work in this implementation.
- [REW Spectrum](https://www.roomeqwizard.com/betahelp/help/html/spectrum.html) shows uniform FFT bins. Its RTA combines energy in fractional octaves. It separates overlap control and display updates. We used fixed 1 s and 20 ms FFTs across the full band as baselines.

These comparisons concern window choices. The [product notes](live-transfer-averaging.md) cover differences in actual grids and scheduling. All numbers below measure the [Rust experiment](../crates/audio-toolkit-analysis/examples/live_windows/main.rs).

## Replay by frame

Use the [project sample rate](../crates/audio-toolkit-gui/src/capture/setup.rs) for new recordings. Replay at the recorded rate. The table gives integer frame counts. The first four lengths also apply when choosing one of those windows across the full band.

| Rate in Hz | 1 s | 200 ms | 60 ms | 20 ms | Live hop | Impulse length | Impulse hop |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 44,100 | 44,100 | 8,820 | 2,646 | 882 | 441 | 132,300 | 4,410 |
| 48,000 | 48,000 | 9,600 | 2,880 | 960 | 480 | 144,000 | 4,800 |
| 88,200 | 88,200 | 17,640 | 5,292 | 1,764 | 882 | 264,600 | 8,820 |
| 96,000 | 96,000 | 19,200 | 5,760 | 1,920 | 960 | 288,000 | 9,600 |
| 176,400 | 176,400 | 35,280 | 10,584 | 3,528 | 1,764 | 529,200 | 17,640 |
| 192,000 | 192,000 | 38,400 | 11,520 | 3,840 | 1,920 | 576,000 | 19,200 |

1. Keep the original stream frame of the first contiguous sample A after start or reset. With length N and hop H, observation j uses `[E − N, E)`, where `E = A + N + jH` and j starts at zero. Publish each band once full. The lengths are multiples of their hops, so all available live bands end together. Process every due end regardless of callback size, redraw or visibility.
2. The recorded mixer feed sets time zero. For integer reference delay D, pair microphone frames `[E − N, E)` with reference frames `[E − N − D, E − D)`. A negative D needs future reference samples. Wait until both ranges exist. Skip windows that cross a reset. For fractional delays retain the exact signed seconds, the versioned alignment method and its extra source frames. Shifting the phase after windowing cannot recover missing overlap.
3. At a capture cutoff keep the last completed end per result, including the independent impulse end. Store actual frame ranges, the recording's stream origin, channel roles, settings, validity, reset points and [averaging history](live-transfer-averaging.md#replay-implications-for-audio-toolkit). Retain the union of required audio and at least the last 10 s when available. Convert stream positions to array indices by subtracting the recording origin. Never restart the hop sequence at the cropped buffer's first sample.
4. Discard windows across gaps, reference loss or skipped analysis intervals and restart on contiguous input as in [ADR 0005](adr/0005-separate-input-collection-from-playback.md). Use `f32` samples and widen directly for `f64` weights, FFTs, accumulation, times and `Complex64` results. This gives live and offline analysis the same numerical path under [ADR 0006](adr/0006-use-double-precision-for-offline-analysis.md). The cost measurements below use double precision.

For example, with A = 0 at 48 kHz and a cutoff at frame 181,777, the latest scheduled live end is 181,440. The treble uses [180,480, 181,440). The impulse ends at 177,600 and uses [33,600, 177,600). This assumes zero compensation and a worker caught up with the stream.

## Reproduce the comparison

```sh
cargo run --locked --release -p audio-toolkit-analysis --example live_windows
```

The [shared sample arrays for #139](../crates/audio-toolkit-measurement/tests/common/live.rs) simulate a split mixer feed. Each noise recording covers frames [0, 192,000) at 48 kHz. Multiply Mulberry32 noise with seed 42 by 0.25. Send one copy to the reference and the other through the specified path to the microphone. Use zero before frame zero, no added noise and no compensation. Each case starts fresh.

### Peak resolution and update latency

For steady signals use `sum(conj(X) × Y) / sum(|X|²)` with reference X and microphone Y over all ends from 96,000 through 192,000 inclusive. The 480 and 1,920 frame hops give 201 and 51 observations respectively. Overlap makes these observations correlated. Run a peaking EQ with +9 dB at 60 Hz and Q = 12. Report the highest native bin in 40 through 80 Hz.

For the step, halve microphone gain at frame 96,001. Use single observations of Y/X at the nearest bins to 60 Hz and 6 kHz. Report the first end that stays within 0.5 dB of −6.0206 dB through frame `144,000 + hop`. Times measure audio frames since the step, rounded to milliseconds. They exclude hardware, scheduling and display delays.

| Grid | Peak Hz | Peak dB at 10 / 40 ms hops | Bass settling ms at 10 / 40 | Treble settling ms at 10 / 40 |
| --- | ---: | ---: | ---: | ---: |
| Fixed 1 s | 60 | 8.65 / 8.65 | 870 / 880 | 720 / 640 |
| Fixed 20 ms | 50 | 0.93 / 1.40 | 20 / 40 | 20 / 40 |
| FFT bank | 60 | 8.65 / 8.65 | 870 / 880 | 20 / 40 |
| Per frequency | 59.93 | 8.47 / 8.46 | 700 / 720 | 20 / 40 |

The short FFT samples 50 Hz instead of 60 Hz. The logarithmic grid samples 5,915.41 Hz instead of 6 kHz. A coarser hop can skip an excursion outside tolerance, as in the long FFT. These are single step placements. For the bank at 10 ms, require peak frequency within 1 Hz, level within 0.5 dB and settling within 1 s and 30 ms respectively on this fixture.

### Missed transients

Inject a 6 kHz cosine of amplitude 1 into silence at frames [96,001, 96,025). The peak unnormalized transform magnitude near 6 kHz is 11.98 for the bank and short FFT, 11.87 for the logarithmic grid and 12.00 for the long FFT at a 10 ms hop. At 40 ms only the long FFT sees the burst, at 11.95. All others report zero at that bin.

Also count isolated unit pulses at every integer offset within a hop. A pulse reaches at least half amplitude when it falls in the middle half of any Hann window, endpoints included. Require zero misses at 10 ms. All four lengths pass for all 480 offsets. At 40 ms the 20 ms window misses 1,439 of 1,920 offsets and the 60 ms window misses 479. The longer windows miss none. This measures window coverage. A later average or display refresh can still obscure a transient.

### Residual delay and band boundaries

Delay the microphone by 48 or 816 frames. At the 10 ms hop, compare the steady estimate with `exp(−2πif × delay_seconds)` at each native frequency from 4 through 20 kHz. Report RMS wrapped phase error and mean dB magnitude error with equal weight per bin.

| Grid | 1 ms phase | 1 ms level | 17 ms phase | 17 ms level |
| --- | ---: | ---: | ---: | ---: |
| Fixed 1 s | 0.07° | 0.00 dB | 1.20° | −0.02 dB |
| Fixed 20 ms and bank | 0.55° | −0.14 dB | 104.89° | −25.33 dB |
| Per frequency | 0.59° | −0.14 dB | 108.58° | −24.84 dB |

At 1 ms require less than 1° RMS and less than 0.25 dB absolute mean error for the bank. Check both bins at each cut within 0.5° and 0.1 dB individually. The table gives signed errors on the lower and upper sides.

| Neighbors in Hz | Phase at 1 ms | Level at 1 ms | Phase at 17 ms | Level at 17 ms |
| --- | --- | --- | --- | --- |
| 199 / 200 | +0.02° / −0.09° | +0.005 / −0.002 dB | +0.33° / −1.79° | +0.06 / −0.51 dB |
| 995 / 1,000 | −0.01° / +0.11° | −0.002 / −0.019 dB | 0.00° / +2.13° | −0.45 / −4.60 dB |
| 3,983⅓ / 4,000 | +0.21° / +0.29° | −0.016 / −0.038 dB | +4.87° / +157.03° | −4.90 / −40.57 dB |

At 17 ms the two 20 ms windows share only 3 ms of source material near the tapered edges. Phase becomes unreliable. Changing gain during an observation can also produce a temporary discontinuity because neighboring bands include different amounts of older audio.

### Dedicated impulse

Use a 3 s periodic Hann and a 100 ms hop, with 96⅔% overlap. This costs 3 s at startup but gives a uniform grid at ⅓ Hz and a signed circular lag range of [−1.5, 1.5) s. Interpret indices at or above N/2 as index minus N. Longer delays can wrap, and tapering can attenuate distant arrivals. The lag range alone gives no accuracy guarantee.

For this broadband fixture, inverse transform the full complex Y/X with 1/N scaling. Add a direct tap of 1 at frame 816 and a reflection of 0.25 at frame 1,200. Across all 11 ends from 144,000 through 192,000 the strongest arrival and strongest subsequent sample landed at exactly those lags. Maximum amplitude errors were 0.000576 and 0.000645. Allow one frame and 0.001 absolute amplitude error on this fixture. A missing or weak reference needs explicit handling before division in production.

## CPU and peak memory

Apple M3 Max, macOS 15.8.5, Rust 1.101.0, RustFFT 6.4.1, release build. Run one fresh process per cell three times. Report median user plus system CPU milliseconds and maximum resident set in MiB across runs, using macOS `wait4`. Each process includes setup, four seconds of input arrays, plans, kernels and one second of analysis. Process pairs sequentially with shared plans. Number pairs starting at zero. Pair i uses seed 42 + i and delay 48 × (i + 1) frames. Analyze ends strictly after 144,000 through 192,000. Compute Y/X per observation. The impulse row includes the inverse FFT.

| Method | Hop ms | One pair CPU ms | Peak MiB | Three pairs CPU ms | Peak MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| Fixed 1 s | 10 | 113 | 7.1 | 333 | 11.8 |
| Fixed 1 s | 40 | 30 | 6.5 | 86 | 13.2 |
| Fixed 20 ms | 10 | 3 | 3.2 | 5 | 6.1 |
| Fixed 20 ms | 40 | 2 | 3.1 | 4 | 6.1 |
| FFT bank | 10 | 119 | 6.7 | 357 | 10.0 |
| FFT bank | 40 | 34 | 6.9 | 94 | 10.3 |
| Per frequency | 10 | 546 | 52.6 | 1,546 | 55.6 |
| Per frequency | 40 | 157 | 52.4 | 410 | 55.5 |
| Impulse | 100 | 54 | 17.4 | 153 | 24.8 |

After the release run above, use the method, pair count and hop in frames as arguments. On macOS this measures the bank with three pairs at a 10 ms hop.

```sh
/usr/bin/time -l target/release/examples/live_windows bank 3 480
```

Use `long`, `short`, `bank` or `log` with 1 or 3 pairs and hops of 480 or 1920. Use `impulse` with 4800. The direct sums store a complex coefficient per sample per frequency. Other implementations can trade memory for computation. These figures exclude capture, averaging, coherence and redraws. Measure sustained throughput and deadline misses on target hardware at higher rates before setting a channel limit.
