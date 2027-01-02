# Analysis windows for live tuning

Use four full-rate FFTs for [live tuning](https://github.com/ForsakenHarmony/audio-toolkit/issues/140). Update the 1 s bass window every 40 ms and the three shorter windows every 10 ms. Across six rates and three seeds, the bank located a 9 dB peak at 60 Hz in every run. It measured 7.94 to 9.00 dB and followed a gain change at 6 kHz in 10 to 20 ms.

**Align the reference first.** A residual delay of 17 ms made the short treble windows unusable. Offer a single long FFT for inspecting unaligned paths or narrow peaks above the bass range. Compute the impulse independently, even when hidden. These are recommendations for [#150](https://github.com/ForsakenHarmony/audio-toolkit/issues/150). The experiment leaves estimator and averaging choices to [#142](https://github.com/ForsakenHarmony/audio-toolkit/issues/142) and [#141](https://github.com/ForsakenHarmony/audio-toolkit/issues/141).

## Frequency grid

Use the same periodic Hann on both inputs, with weight `0.5 − 0.5 cos(2πi/N)` at index `0 ≤ i < N`. Take one FFT per channel per row without padding or resampling. At each boundary the upper band owns the first bin. Include Nyquist once. Overlap is `1 − hop/N` for hops up to N.

| Frequency in Hz | Window | FFT indices, inclusive | Spacing | Overlap at 10 ms | Overlap at 40 ms |
| --- | ---: | --- | ---: | ---: | ---: |
| 0 to below 200 | 1 s | 0 to 199 | 1 Hz | 99% | 96% |
| 200 to below 1,000 | 200 ms | 40 to 199 | 5 Hz | 95% | 80% |
| 1,000 to below 4,000 | 60 ms | 60 to 239 | 16⅔ Hz | 83⅓% | 33⅓% |
| 4,000 through Nyquist | 20 ms | 80 to N/2 | 50 Hz | 50% | 20 ms gap |

Use the same hops for the corresponding fixed windows. The cuts give at least 40 cycles at the start of each shorter band. Spacing describes the sampling grid. The Hann response to a sinusoid has its first zeros two spacings on either side. Two adjacent bins need not resolve two peaks.

Keep each native frequency `k × rate/N`, its complex estimate, validity and window identity. Preserve weak or missing bins as gaps. Keep the aligned recordings for calibration and new analyses. Apply calibration at native frequencies before display smoothing. Derive phase and exports from the native data. Do not interpolate across cuts or use the stitched grid for an inverse FFT.

### Alternatives

- [Smaart MTW](https://support.rationalacoustics.com/support/solutions/articles/150000184610-what-is-mtw-multi-time-window-) uses smaller FFTs at progressively lower sample rates for roughly 1 Hz bass spacing. Our bank uses longer transforms at the original rate to avoid decimation filters and their timing corrections.
- [Open Sound Meter LTW](https://opensoundmeter.com/static/manuals/v1.5.pdf#page=27) describes individual windows at 24 frequencies per octave. We evaluated direct complex sums at `20 × 2^(j/24)` Hz for integers j starting at zero through 20 kHz. Each kernel holds 48 cycles rounded to the nearest frame, limited to 20 ms through 1 s. The grid has 240 points, with about 1.76 Hz between neighbors near 60 Hz. At 60 Hz the window spans about 800 ms. Above 2.4 kHz it stays at 20 ms. At a 10 ms hop the overlap ranges from 99% to 50%. At 40 ms it falls from 96% to a 20 ms gap. The grid avoids hard band cuts but loses high-frequency samples and requires more work in this implementation.
- [REW Spectrum](https://www.roomeqwizard.com/betahelp/help/html/spectrum.html) shows uniform FFT bins. Its RTA combines energy in fractional octaves. It separates overlap control and display updates. We used fixed 1 s and 20 ms FFTs across the full band as baselines.

These comparisons concern window choices. The [product notes](live-transfer-averaging.md) cover differences in actual grids and scheduling. All numbers below measure the [Rust experiment](../crates/audio-toolkit-analysis/examples/live_windows/main.rs).

## Replay by frame

Use the [project sample rate](../crates/audio-toolkit-gui/src/capture/setup.rs) for new recordings. Replay at the recorded rate. The table gives integer frame counts. The first four lengths also apply when choosing one of those windows across the full band.

| Rate in Hz | 1 s | 200 ms | 60 ms | 20 ms | Bass hop | Upper hop | Impulse length | Impulse hop |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 44,100 | 44,100 | 8,820 | 2,646 | 882 | 1,764 | 441 | 132,300 | 4,410 |
| 48,000 | 48,000 | 9,600 | 2,880 | 960 | 1,920 | 480 | 144,000 | 4,800 |
| 88,200 | 88,200 | 17,640 | 5,292 | 1,764 | 3,528 | 882 | 264,600 | 8,820 |
| 96,000 | 96,000 | 19,200 | 5,760 | 1,920 | 3,840 | 960 | 288,000 | 9,600 |
| 176,400 | 176,400 | 35,280 | 10,584 | 3,528 | 7,056 | 1,764 | 529,200 | 17,640 |
| 192,000 | 192,000 | 38,400 | 11,520 | 3,840 | 7,680 | 1,920 | 576,000 | 19,200 |

1. Keep the original stream frame of the first contiguous sample A after start or reset. With length N and hop H, observation j uses `[E − N, E)`, where `E = A + N + jH` and j starts at zero. Publish each band as soon as its first complete window arrives. Bass updates then coincide with every fourth upper-band update. Keep separate observation counts and timestamps. Between bass updates, the last bass observation can be 30 ms older than the upper bands. Never count that observation twice in an average. Process every due end regardless of callback size, redraw or visibility.
2. The recorded mixer feed sets time zero. For integer reference delay D, pair microphone frames `[E − N, E)` with reference frames `[E − N − D, E − D)`. A negative D needs future reference samples. Wait until both ranges exist. Skip windows that cross a reset. For fractional delays retain the exact signed seconds, the versioned alignment method and its extra source frames. Shifting the phase after windowing cannot recover missing overlap.
3. [Capture live](https://github.com/ForsakenHarmony/audio-toolkit/issues/157) keeps the latest completed result at the command, including its own band and impulse ends. A pending update cannot replace it.
4. [Capture all](https://github.com/ForsakenHarmony/audio-toolkit/issues/158) fixes membership, settings and audio at one exclusive input cutoff C. For each running measurement and window, choose the latest scheduled E with both channel ranges available by C, including alignment support. For integer D this requires `max(E, E − D) ≤ C`. Finish outstanding analysis asynchronously at those ends. Preserve a failure at the requested position instead of substituting an older result.
5. Store actual frame ranges, the recording's stream origin, channel roles, settings, validity, reset points and [averaging history](live-transfer-averaging.md#replay-implications-for-audio-toolkit). Retain the union of required audio and at least the last 10 s when available. Convert stream positions to array indices by subtracting the recording origin. Never restart the hop sequence at the cropped buffer's first sample.
6. Discard windows across gaps, reference loss or skipped analysis intervals and restart on contiguous input as in [ADR 0005](adr/0005-separate-input-collection-from-playback.md).

For example, suppose A = 0, C = 181,777 and the reference delay is zero at 48 kHz. Capture all uses these frame ranges for the latest observation of each window on both channels, even if a worker falls behind.

| Window | First frame | Exclusive end |
| --- | ---: | ---: |
| 1 s | 132,480 | 180,480 |
| 200 ms | 171,840 | 181,440 |
| 60 ms | 178,560 | 181,440 |
| 20 ms | 180,480 | 181,440 |
| 3 s impulse | 33,600 | 177,600 |

[ADR 0006](adr/0006-use-double-precision-for-offline-analysis.md) leaves live precision open. Keep `f32` samples and widen directly for `f64` weights, FFTs, accumulation, times and `Complex64` results. This lets live and offline analysis share one numerical path. We measured its cost below. We did not benchmark single-precision FFTs.

## Reproduce the comparison

```sh
cargo run --locked --release -p audio-toolkit-analysis --example live_windows
target/release/examples/live_windows rates
```

The [shared sample arrays for #139](../crates/audio-toolkit-measurement/tests/common/live.rs) simulate a split mixer feed. The first command compares uniform hops. Each noise recording covers frames [0, 192,000) at 48 kHz. Multiply Mulberry32 noise with seed 42 by 0.25. Send one copy to the reference and the other through the specified path to the microphone. Use zero before frame zero, no added noise and no compensation. Each case starts fresh.

For the uniform-hop comparisons, synchronize all grids at frame 96,000, exactly 2 s. The step and burst start one frame after that observation ends. Evaluate both at every hop from `96,000 + hop` through `144,000 + hop` inclusive. For a 20 ms window with a 40 ms hop, starting at the first full window would shift these ends by 20 ms. The recommended mixed schedule already has an end at 2 s for every band.

### Peak resolution and update latency

For steady signals use `sum(conj(X) × Y) / sum(|X|²)` with reference X and microphone Y over all ends from 96,000 through 192,000 inclusive. The 480 and 1,920 frame hops give 201 and 51 observations respectively. Overlap makes these observations correlated. Run a peaking EQ with +9 dB at 60 Hz and Q = 12. Report the highest native bin in 40 through 80 Hz.

For the step, halve microphone gain at frame 96,001. Use single observations of Y/X at the nearest bins to 60 Hz and 6 kHz. Report the first end that stays within 0.5 dB of −6.0206 dB through frame `144,000 + hop`. Times measure audio frames since the step, rounded to milliseconds. They exclude hardware, scheduling and display delays.

| Grid | Peak Hz | Peak dB at 10 / 40 ms hops | Bass settling ms at 10 / 40 | Treble settling ms at 10 / 40 |
| --- | ---: | ---: | ---: | ---: |
| Fixed 1 s | 60 | 8.65 / 8.65 | 870 / 880 | 720 / 640 |
| Fixed 20 ms | 50 | 0.93 / 1.40 | 20 / 40 | 20 / 40 |
| FFT bank | 60 | 8.65 / 8.65 | 870 / 880 | 20 / 40 |
| Per frequency | 59.93 | 8.47 / 8.46 | 700 / 720 | 20 / 40 |

The short FFT samples 50 Hz instead of 60 Hz. The logarithmic grid samples 5,915.41 Hz instead of 6 kHz. A coarser hop can skip an excursion outside tolerance, as in the long FFT. These are single step placements. Using the 40 ms hop for bass added 10 ms of settling time in this run and left the peak unchanged to two decimal places. The mixed schedule keeps the 10 ms treble response.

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

The table gives signed errors for the recommended mixed schedule on the lower and upper sides of each cut.

| Neighbors in Hz | Phase at 1 ms | Level at 1 ms | Phase at 17 ms | Level at 17 ms |
| --- | --- | --- | --- | --- |
| 199 / 200 | +0.02° / −0.09° | +0.005 / −0.002 dB | +0.35° / −1.79° | +0.07 / −0.51 dB |
| 995 / 1,000 | −0.01° / +0.11° | −0.002 / −0.019 dB | 0.00° / +2.13° | −0.45 / −4.60 dB |
| 3,983⅓ / 4,000 | +0.21° / +0.29° | −0.016 / −0.038 dB | +4.87° / +157.03° | −4.90 / −40.57 dB |

At 17 ms the two 20 ms windows share only 3 ms of source material near the tapered edges. Phase becomes unreliable. Changing gain during an observation can also produce a temporary discontinuity because neighboring bands include different amounts of older audio.

### Dedicated impulse

Use a 3 s periodic Hann and a 100 ms hop, with 96⅔% overlap. This costs 3 s at startup but gives a uniform grid at ⅓ Hz and a signed circular lag range of [−1.5, 1.5) s. Interpret indices at or above N/2 as index minus N. Longer delays can wrap, and tapering can attenuate distant arrivals. The lag range alone gives no accuracy guarantee.

For this broadband fixture, inverse transform the full complex Y/X with 1/N scaling. Add a direct tap of 1 at frame 816 and a reflection of 0.25 at frame 1,200. Across all 11 ends from 144,000 through 192,000 the strongest nonnegative arrival and strongest subsequent positive lag landed at exactly those lags. Maximum amplitude errors were 0.000576 and 0.000645. A missing or weak reference needs explicit handling before division in production.

### Limits across sample rates

The `rates` command runs the mixed schedule at all six rates with seeds 7, 42 and 99. Scale the four-second recording, window ends, hops and step position by time. Place the step one frame after 2 s. Round the 1, 17 and 25 ms delays to the nearest frame, rounding ties up. Compare phase with the actual integer delay. The bass estimate uses 51 observations and the upper bands use 201. Each impulse run checks 11 observations.

Use these regression limits for [#150](https://github.com/ForsakenHarmony/audio-toolkit/issues/150) with these exact fixtures and estimators. They allow for the spread across runs. Different noise draws, alignment, estimators or histories can change the errors.

| Measurement | Observed across 18 runs | Limit |
| --- | --- | --- |
| 60 Hz peak | 60 Hz, 7.94 to 9.00 dB | Within 1 Hz and 1.5 dB of target |
| Bass / treble settling | 680 to 960 ms / 10 to 20 ms | At most 1 s / 30 ms |
| Treble at 1 ms | 0.52° to 0.60° RMS, mean −0.147 to −0.140 dB | Below 1° RMS and 0.25 dB absolute mean |
| Worst absolute error at the six boundary bins at 1 ms | 1.33° and 0.285 dB | Below 2° and 0.4 dB per bin |
| Direct and reflected arrivals | Exact lags, maximum amplitude errors 0.001373 and 0.001112 | Exact frames and below 0.003 absolute error |

## CPU and peak memory

Apple M3 Max, macOS 15.8.5, Rust 1.101.0, RustFFT 6.4.1, release build. Run one fresh process per cell three times. Report median user plus system CPU milliseconds and maximum resident set in MiB across runs, using macOS `wait4`. Each process includes setup, four seconds of input arrays, plans, kernels and one second of analysis. Process pairs sequentially with shared plans. Number pairs starting at zero. Pair i uses seed 42 + i and delay (i + 1) ms. Analyze ends strictly after 3 s through 4 s. Compute Y/X per observation. Each impulse run includes the inverse FFT.

| Rate kHz | Method | Hop ms | One pair CPU ms | Peak MiB | Three pairs CPU ms | Peak MiB |
| ---: | --- | ---: | ---: | ---: | ---: | ---: |
| 48 | Fixed 1 s | 10 | 118 | 13.9 | 342 | 19.9 |
| 48 | Fixed 1 s | 40 | 31 | 6.5 | 88 | 10.2 |
| 48 | Fixed 20 ms | 10 | 3 | 3.1 | 6 | 6.1 |
| 48 | Fixed 20 ms | 40 | 2 | 3.2 | 4 | 6.1 |
| 48 | FFT bank | 10 | 124 | 7.4 | 360 | 10.5 |
| 48 | FFT bank | 40 | 33 | 6.6 | 94 | 9.9 |
| 48 | Per frequency | 10 | 545 | 52.7 | 1,566 | 55.7 |
| 48 | Per frequency | 40 | 156 | 52.3 | 413 | 55.5 |
| 48 | FFT bank | 40 / 10 | 45 | 6.4 | 131 | 9.4 |
| 48 | Impulse | 100 | 57 | 21.8 | 161 | 40.3 |
| 192 | FFT bank | 10 | 515 | 20.8 | 1,497 | 33.6 |
| 192 | FFT bank | 40 / 10 | 181 | 20.9 | 538 | 33.0 |
| 192 | Impulse | 100 | 222 | 64.9 | 648 | 76.5 |

For three pairs the slower bass cadence cut CPU time by 64% at both rates. At 192 kHz the mixed bank and impulse together took about 1.19 CPU seconds per second of audio in separate runs. Plan to distribute independent work across cores at that load. These totals cannot establish whether updates meet their deadlines.

After the release run above, pass the method, pair count, hop in frames and rate in Hz. On macOS this measures the recommended bank with three pairs at 48 kHz.

```sh
/usr/bin/time -l target/release/examples/live_windows mixed 3 480 48000
```

Use `long`, `short`, `bank` or `log` with 1 or 3 pairs and hops of 10 or 40 ms. For `mixed` pass the 10 ms upper hop. For `impulse` pass 100 ms. Convert each hop to frames at the chosen rate. The direct sums store a complex coefficient per sample per frequency. Other implementations can trade memory for computation. These figures exclude capture, averaging, coherence and redraws.
