# Which transfer estimate should live measurements use?

The [study for #142](https://github.com/ForsakenHarmony/audio-toolkit/issues/142) recommends **H1 and the magnitude of H1** for the [live analyzer in #150](https://github.com/ForsakenHarmony/audio-toolkit/issues/150). On a mixer feed that varied by 20 dB with independent microphone noise, the fixed FFT gave 0.49 dB RMS magnitude error with H1 and 1.04 dB with the mean of complex ratios. H1 gives less weight to observations where division by a small reference amplifies noise.

Use the chosen complex estimate at each native frequency for phase, FRD magnitude and phase, and later processing. To export without compensation, restore the delay by multiplying by `exp(−j 2π f d)` for reference delay `d` in seconds. Leave weak bins as gaps in the frequency response. At exact cancellation the magnitude is −∞ dB and phase is undefined.

For the impulse, compute the same complex estimate on a dedicated uniform FFT grid. Keep the validity mask. In the inverse FFT buffer alone, set missing bins to zero and mirror the positive frequencies by complex conjugation. Divide the inverse sum by the FFT length. Never substitute display magnitudes. With no valid bins, report the impulse as unavailable. With partial coverage, identify the impulse as band limited. Missing frequencies can reduce the peak and cause ringing.

## When the choice matters

Let `X` be the recorded reference spectrum, `Y` the microphone spectrum and `R = Y/X`. All means below give the same temporal weight to each valid observation.

| Choice | Calculation | When to use it |
| --- | --- | --- |
| [H1](https://www.artalabs.hr/download/ARTA-user-manual.pdf#page=60) | `mean(conj(X) × Y) / mean(abs(X)²)` | Estimate a stable path with a clean feed. Each ratio gets weight proportional to reference power. A loud passage can dominate after a gain change. |
| Mean complex ratio | `mean(R)` | Give quiet and loud passages equal influence when both have enough signal. Use this for a time average of a changing path. |
| Mean dB | `mean(20 log10(abs(R)))` | Read a typical level across phase changes when equal dB rises and falls should cancel. A zero ratio drives the mean to −∞. |
| Mean linear magnitude | `mean(abs(R))` | Compare typical amplitude with an instrument that averages linear ratios. Large ratios have more influence than in a dB mean. |
| RMS magnitude | `sqrt(mean(abs(R)²))` | Compare mean squared gain across observations. Occasional large ratios dominate. This differs from a ratio of total channel powers. |

Keep the last three choices display-only. For the first release, keep H1 fixed. A separate mean dB trace would help diagnose phase cancellation. The experiment gives little reason to put all five choices in the live controls.

[H1 assumes noise uncorrelated with the system input](https://www.mathworks.com/help/signal/ref/tfestimate.html). Independent noise added to the reference input raises the denominator without a corresponding increase in the cross-spectrum. Here the fixed FFT underestimated gain by 3.65 dB on average. Switching to complex ratios also underestimated it, by 3.96 dB. Check the feed before trusting either result.

## Reproduce the comparison

Run the [estimator tests](../crates/audio-toolkit-analysis/tests/live_estimators.rs) to print the numerical results.

```sh
cargo test --locked -p audio-toolkit-analysis --test live_estimators -- --nocapture --test-threads=1
```

The [shared sample arrays](../crates/audio-toolkit-measurement/tests/common/live.rs) cover the mixer feed and one microphone for [#139](https://github.com/ForsakenHarmony/audio-toolkit/issues/139). The reference and microphone arrays share one 48 kHz clock. The recorded feed sets time zero. Split the feed before the delayed path, then add independent input noise. Store samples as `f32` and analyze in [double precision](adr/0006-use-double-precision-for-offline-analysis.md).

- Start each recording at frame 0. Use 32,768 frames of Mulberry32 uniform noise seeded at 42, scaled by 0.25. Seeds 43 and 44 drive reference and microphone noise. Unless specified, both noise gains are zero. Delay the microphone by 48 samples, multiply by 0.5 and apply 48 samples of reference delay.
- End 16 periodic Hann windows at frames `E − 512i` for `i = 0…15`, with exclusive end `E = 32768`. Use the 4,096-point FFT for the fixed trace and impulse. The frequency-dependent trace uses that FFT below 3 kHz and 512 points above, including 3 kHz. Overlap is 87.5% and 0%. These settings isolate estimator behavior. [#140](https://github.com/ForsakenHarmony/audio-toolkit/issues/140) chooses production windows.
- Before any division, skip each observation whose bin power is at or below 0.00001 times that window's peak reference bin power. Average the surviving observations. No survivors means a gap. This experimental cutoff leaves reference loss and recovery to [#143](https://github.com/ForsakenHarmony/audio-toolkit/issues/143).
- For each FFT length `N` and reference delay `D` in samples, retain both channels over `[E − N − 15 × 512 − D, E)`. At the default delay the long window history starts at 20,944 and the short at 24,528. Recompute using only those slices. Both complex estimates, all summaries and gap positions matched exactly, including each gain step update. This checks in-memory replay. [#160](https://github.com/ForsakenHarmony/audio-toolkit/issues/160) covers reopening a project.

### Two observations

Repeat the first N feed samples twice with no delay. Use two nonoverlapping windows and inspect 1,500 Hz at both FFT sizes. The last three columns report dB.

| Responses | Reference amplitude ratio, first to second | H1 | Mean ratio | Mean dB | Linear | RMS |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| +0.5, −0.5 | 1:1 | 0 | 0 | −6.021 | −6.021 | −6.021 |
| +0.25, +0.5 | 2:1 | 0.300 | 0.375 | −9.031 | −8.519 | −8.062 |

In the second row halve the feed in the second window. The first window contributes four fifths of H1's weight. Reanalyzing the retained pair with H1, then complex ratios, then H1 returned 0.300, 0.375 and 0.300 without another capture.

### Errors against the known path

Each row gives RMS errors over native bins. Fixed covers 100 Hz up to 20 kHz. Low and high split that range at 3 kHz. Upper bounds are exclusive. Compare with `0.5 exp(−jωr) × (1 + a exp(−jω48))`, where ω is radians per sample, r is residual delay in samples and a is the relative reflection amplitude. Wrap phase differences to ±180°. The first two columns of results give dB and degrees. The remaining columns give dB.

| Path | Band | H1 | Mean ratio | Mean dB | Linear | RMS |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Reflection | Fixed | 0.024 / 0.16 | 0.048 / 0.33 | 0.050 | 0.048 | 0.048 |
| | Low | 0.025 / 0.16 | 0.050 / 0.29 | 0.052 | 0.051 | 0.052 |
| | High | 0.166 / 1.04 | 0.408 / 2.87 | 0.367 | 0.422 | 0.555 |
| Microphone noise | Fixed | 0.492 / 3.12 | 1.039 / 7.03 | 0.822 | 1.060 | 1.596 |
| | Low | 0.456 / 3.36 | 1.279 / 7.84 | 0.787 | 0.977 | 1.448 |
| | High | 0.233 / 1.53 | 2.322 / 16.48 | 1.885 | 3.407 | 5.417 |
| Reference noise | Fixed | 4.543 / 17.63 | 5.509 / 30.78 | 3.328 | 2.860 | 3.912 |
| | Low | 4.458 / 16.89 | 5.527 / 32.76 | 3.177 | 3.117 | 4.554 |
| | High | 3.709 / 8.02 | 7.941 / 26.26 | 7.721 | 4.101 | 2.813 |
| 4 ms residual | Fixed | 0.208 / 3.35 | 0.660 / 7.01 | 0.341 | 0.596 | 1.162 |
| | Low | 0.256 / 3.26 | 0.578 / 5.44 | 0.355 | 0.576 | 1.122 |
| | High | 8.828 / 29.48 | 8.039 / 65.16 | 1.987 | 4.209 | 7.162 |

- Add the reflection 48 samples after the direct arrival at one quarter its amplitude. In the two noise cases omit the reflection and alternate feed scales 0.25 and 0.025 every 2,048 samples. Add 0.0125 microphone noise or 0.125 reference noise. Without noise or reflection, both feed patterns recovered the gain to within 1e−8 dB.
- Delay the microphone by 240 samples. Both inverse FFTs peaked at samples 240, 192 and 0 with reference delays of 0, 48 and 240 samples. The other broadband cases peaked at 0. At 192 samples of residual delay the short windows see different parts of the feed. Even the smaller mean dB error hides large phase errors. Full compensation restored the clean result.
- Replace the feed with 750 Hz and 6 kHz sines of amplitude 0.25 and a 12 kHz sine of amplitude 0.00025. Add 0.0125 microphone noise. Only six bins survived out of 2,049 and 257 respectively, the two strong tones and their Hann neighbors. Both estimates recovered gain within 0.01 at the strong tones. All methods left gaps at 1.5 and 12 kHz. These sparse data cannot establish a unique impulse arrival.

### Band-limited impulse

Low-pass the seeded feed with eight passes of a two-sample moving average before the split. Each pass averages the current and preceding sample and leaves frame 0 unchanged. With the default path and compensation, 1,347 of 2,049 bins survived, including DC and excluding Nyquist. Both estimates peaked at frame 0. The expected peak is the gain times the fraction of surviving two-sided bins, `0.5 × 2693 / 4096 = 0.32873535`. The gain in each excited bin remains 0.5. With a silent feed and 0.0125 microphone noise, neither estimator supplied an impulse.

### Settling after a gain change

At microphone frame 16,384, double gain from 0.25 to 0.5. Either hold the feed constant in level or reduce it by 20 dB at frame 16,336. Starting at the step, advance E by 512 through 32,768. Report the first update at which RMS magnitude error enters and stays within 0.25 dB, in milliseconds rounded to the nearest millisecond.

| Feed | Band | H1 | Mean ratio | Mean dB | Linear | RMS |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Steady | Fixed | 213 | 224 | 213 | 224 | 235 |
| | Low | 213 | 213 | 213 | 213 | 213 |
| | High | 171 | 171 | 171 | 171 | 160 |
| Quieter | Fixed and low | 235 | 235 | 235 | 235 | 245 |
| | High | 171 | 171 | 171 | 171 | 160 |

### Proposed regression limits

Apply these to this seed, rate and window schedule. They do not predict hardware accuracy.

- For the aligned direct path allow 1e−8 dB and 1e−8° RMS error. For H1 with the reflection allow 0.03 dB and 0.2° on the long FFT, 0.2 dB and 1.2° on the short FFT. With microphone noise allow 0.55 dB and 3.5° in each band.
- Require the exact integer impulse peak, exact gap positions and H1 settling within one hop of the table. On the same build require identical replay. Across builds allow 1e−10 absolute complex error on the clean direct path.
- Treat reference noise and large residual delay as failure cases. Check for downward bias with reference noise. At 4 and 5 ms residual delay, expect both complex estimates to have less than 8° RMS phase error on the fixed FFT and over 25° in the short treble windows.
