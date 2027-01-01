# Live transfer function averaging

For [Milestone 3](roadmap.md#milestone-3-measure-a-live-transfer-function), **Capture live** must reproduce magnitude, phase and coherence from a bounded recording. The analysis window determines how much audio each observation sees. The hop determines how often it updates. Live averaging determines which observations contribute and how.

## Smaart v9

**MTW** (Multi Time Window) combines FFTs at progressively lower sample rates. Long bass windows give about 1 Hz resolution. Short treble windows make coherence more sensitive to misalignment. [Suite v9.0](https://downloads.rationalacoustics.com/documentation/smaart-v9/Whats_New_in_Smaart_v9.pdf#page=21) computes and captures both single-FFT and [MTW](https://support.rationalacoustics.com/support/solutions/articles/150000184610-what-is-mtw-multi-time-window-) results and can show MTW coherence with either.

The [standard cadence](https://downloads.rationalacoustics.com/documentation/smaart-v9/Whats_New_in_Smaart_v9.pdf#page=20) is 24 observations/s, about 41.7 ms apart. A [roughly one-second bass window](https://downloads.rationalacoustics.com/documentation/smaart-v9/Smaart_LE_v9.1_User_Guide.pdf#page=52) would overlap by about 96%. V9 adopted [v8.5 MTW+](https://support.rationalacoustics.com/support/solutions/articles/150000071459-what-is-legacy-mtw-), running [extra short FFTs](https://downloads.rationalacoustics.com/documentation/smaart-v9/Whats_New_in_Smaart_v9.pdf#page=22) to cover gaps in the treble. The exact band boundaries, hops and overlap per band remain unspecified.

| Transfer function control | What changes |
| --- | --- |
| **Avg** | [LE 9.1](https://downloads.rationalacoustics.com/documentation/smaart-v9/Smaart_LE_v9.1_User_Guide.pdf#page=76) maps 1–3 to the last 2, 4 or 8 observations with equal weights. [Rational Acoustics](https://support.rationalacoustics.com/support/solutions/articles/150000054897-what-do-the-averaging-values-1-10-mean-in-smaart-) describes 4–10 as progressively stronger weighting with faster response in the treble. Default 6 has a nominal “2 Sec” label in LE. Actual integration varies by frequency. Exact weights and history limits are unknown. Infinite accumulates until cleared. |
| **Avg Type** | [Polar](https://support.rationalacoustics.com/support/solutions/articles/150000186480) (default) averages each observation’s dB magnitude. Complex averages real and imaginary parts before taking magnitude, so opposing phases can cancel. Phase always uses complex averaging. V9 captures retain both choices. |

[Coherence](https://support.rationalacoustics.com/support/solutions/articles/150000183871) uses the averaging buffer. The cited documentation leaves its precise estimator open. [LE 9.1](https://downloads.rationalacoustics.com/documentation/smaart-v9/Smaart_LE_v9.1_User_Guide.pdf#page=78) holds the previous value in bins with weak reference energy, so different bins can represent different ages.

**Spectrum is separate.** [Suite](https://www.rationalacoustics.com/pages/smaart-suite-features) offers RTA averaging over 2/4/8/16 observations or 1–10 s, plus the [LE options](https://downloads.rationalacoustics.com/documentation/smaart-v9/Smaart_LE_v9.1_User_Guide.pdf#page=76) of None, Fast (125 ms), Slow (1 s) and Infinite. The [v8.5 guide](https://downloads.rationalacoustics.com/documentation/smaart-v8/Smaart-v8-User-Guide.pdf#page=119) describes averaging successive FFT frames for [RTA power](https://downloads.rationalacoustics.com/documentation/smaart-v8/Smaart-v8-User-Guide.pdf#page=120) and using instantaneous spectra for the spectrograph. The v9 feature list gives no exact RTA weighting formula.

## Open Sound Meter

The [v1.5 manual](https://opensoundmeter.com/static/manuals/v1.5.pdf#page=26) describes the controls. Calculations below use [v1.5.2 source](https://github.com/psmokotnin/osm/tree/v1.5.2) at 48 kHz. Each [80 ms timer](https://github.com/psmokotnin/osm/blob/v1.5.2/src/source/measurement.h#L92) tick [drains available paired samples and transforms once](https://github.com/psmokotnin/osm/blob/v1.5.2/src/source/measurement.cpp#L515-L551). The nominal hop is 3,840 samples. Actual hops depend on scheduling and input delivery.

- **FFT** uses [powers 10–16](https://github.com/psmokotnin/osm/blob/v1.5.2/src/meta/metameasurement.cpp#L40-L59). Power 14 gives 16,384 samples, 341 ms, 2.93 Hz spacing and nominally 77% overlap. Power 10 sees 21 ms and can miss the intervening 59 ms.
- **LTW** (Logarithm Time Window) gives [each frequency its own window](https://opensoundmeter.com/static/manuals/v1.5.pdf#page=27). The manual says 24 frequencies per octave. The [code](https://github.com/psmokotnin/osm/blob/v1.5.2/src/math/fouriertransform.cpp#L426-L496) generates 264 points over roughly three decades (20.5 Hz to 20 kHz), about 26.5 per octave on average. Windows shrink from 65,536 samples (1.365 s, 94% overlap) to 211 (4.4 ms, about 76 ms uncovered per nominal hop).

[Off, FIFO and LPF](https://opensoundmeter.com/static/manuals/v1.5.pdf#page=21) act separately on the [linear measurement/reference magnitude ratio, measurement spectrum amplitude and impulse samples](https://github.com/psmokotnin/osm/blob/v1.5.2/src/source/measurement.cpp#L555-L636). Phase uses [unit complex vectors](https://github.com/psmokotnin/osm/blob/v1.5.2/src/math/complex.cpp#L58-L89). Off returns the current observation. [FIFO](https://github.com/psmokotnin/osm/blob/v1.5.2/src/math/averaging.cpp#L21-L78) averages the last 1–100 observations equally, dividing by the available count during startup. [LPF](https://github.com/psmokotnin/osm/blob/v1.5.2/src/math/bessellpf.h#L26-L126) applies a fifth-order recursive Bessel filter across observations. For 0.25, 0.5 and 1 Hz, its coefficients give about 2.24, 1.12 and 0.56 s respectively to first reach 90% of a unit step from reset, counting the first changed observation as time zero.

Even with averaging off, [coherence keeps 21 observations](https://github.com/psmokotnin/osm/blob/v1.5.2/src/source/measurement.cpp#L93-L97). It computes the [magnitude of the summed cross-spectrum divided by the geometric mean of the two summed powers](https://github.com/psmokotnin/osm/blob/v1.5.2/src/math/coherence.cpp#L85-L178). [Store](https://github.com/psmokotnin/osm/blob/v1.5.2/src/source/stored.cpp#L67-L108) serializes frequency and impulse results with [settings in notes](https://github.com/psmokotnin/osm/blob/v1.5.2/src/source/measurement.cpp#L643-L698). Those arrays cannot reconstruct the input pair.

## Room EQ Wizard (REW)

**Live transfer function.** [REW author John Mulcahy](https://www.avnirvana.com/threads/using-rew-with-m-noise-for-aes75-maximum-linear-sound-levels.12927/) reported no plans for dual-channel FFT and coherence in December 2023. Neither the [RTA manual](https://www.roomeqwizard.com/betahelp/help/html/spectrum.html) nor the [V5.40 release notes through beta 157](https://www.roomeqwizard.com/beta.html) document a live transfer function, H1 estimator or coherence formula. The two-input cross-correlation option reduces input noise in harmonic distortion measurements.

**Spectrum and RTA.** [Spectrum](https://www.roomeqwizard.com/betahelp/help/html/spectrum.html) shows equally spaced FFT bins. RTA combines their energy in fractional-octave bands. At 48 kHz a 65,536-sample FFT spans 1.365 s with 0.732 Hz spacing. One FFT per 8,192-sample input block gives a 171 ms hop and 87.5% overlap. **Max Overlap** can reduce the FFT rate. **Update Interval** controls plot redraws.

[Averaging](https://www.roomeqwizard.com/betahelp/help/html/spectrum.html) starts after a full window plus buffer delays. A count of `K` keeps the last `K` observations. Exponential retains the selected fraction of the previous average per update. Forever weights all observations equally since reset. For varying harmonics, magnitude averaging converges to RMS. Coherent averaging combines complex FFT values for supported single-input distortion tests.

**Sweeps.** REW computes the [transfer function from the windowed impulse response](https://www.roomeqwizard.com/betahelp/help/html/primer.html). Its optional [frequency-dependent window](https://www.roomeqwizard.com/betahelp/help/html/analysis.html) acts on the impulse after the left and right windows. A 10-cycle window spans 100 ms at 100 Hz and 1 ms at 10 kHz. This is a separate choice from how much incoming audio a live analyzer uses for each frequency.

[Repetitions](https://www.roomeqwizard.com/betahelp/help/html/makingmeasurements.html) synchronously pre-average sweeps within one measurement. Sample drift can split the impulse peak. REW allows repetitions with loopback timing or no timing reference.

**Separate traces.** [All SPL](https://www.roomeqwizard.com/betahelp/help/html/graph_allspl.html) offers RMS of linear magnitudes, mean dB or a complex vector average that allows phase cancellation. The **+ phase** variants pair RMS or mean dB with vector-averaged phase. This avoids magnitude cancellation but can introduce energy before time zero.

## Replay implications for Audio Toolkit

For `K` consecutive windows of `N` samples at fixed hop `H`, the span is `N + (K − 1) × H` frames per channel before delay compensation. For example, the nominal OSM power-14 coherence history covers 93,184 frames (1.94 s), even with a shorter magnitude FIFO. Keep the contiguous span covering all bands, outputs and delayed channel ranges. A later delay change may need samples outside that span.

To meet the [replay requirement](roadmap.md#milestone-3-measure-a-live-transfer-function), bound history by sample age even when bins stop updating. Keep both aligned inputs, window positions or a deterministic hop, channel roles, reference delay, validity and reset boundaries, and [versioned analysis settings](adr/0007-save-projects-in-redb.md#project-contents). Exclude [windows spanning gaps or reference loss](adr/0005-separate-input-collection-from-playback.md#timing-and-live-control). A finite FIFO fits this model. Recursive or cumulative averaging needs earlier state or all observations since reset for exact replay. A settling time alone gives no exact cutoff.

## Research tickets for Milestone 3

### Compare live transfer function estimators before choosing a default

[Issue #142](https://github.com/ForsakenHarmony/audio-toolkit/issues/142)

Part of [#114](https://github.com/ForsakenHarmony/audio-toolkit/issues/114). Use the same [recordings](milestone-3-tickets.md#a15-provide-deterministic-multichannel-live-audio-fixtures), windows, delay compensation, validity rules and temporal weights for each method. Separate the choice of complex transfer estimate from the way a magnitude trace summarizes successive observations.

For reference spectrum `X` and microphone spectrum `Y`, [H1](https://www.artalabs.hr/download/ARTA-user-manual.pdf#page=60) divides the average of `conj(X) × Y` by the average of `|X|²`. For nonzero reference bins, this weights each complex ratio `Y / X` by reference power. A loud passage can outweigh several quiet ones. [H1 assumes noise uncorrelated with the system input](https://www.mathworks.com/help/signal/ref/tfestimate.html). Noise in the reference can inflate the denominator and bias the estimate low.

- Compare H1 with averaging complex ratios directly. For magnitude, also compare mean dB, mean linear magnitude and RMS magnitude. Record what each method reports when two equal-level responses have opposite phase.
- Use deterministic fixtures with known gain, delay and reflections. Vary reference level, add independent noise to each channel separately, leave some frequency bands unexcited and change gain mid-average. Include a residual delay large enough to affect short windows.
- Report magnitude and phase errors, impulse peak timing, time to settle after a change, and behavior in weak bins. Check fixed FFTs and frequency-dependent windows. Reproduce the results offline from retained samples.

Publish the fixtures, numerical comparisons and proposed tolerances. Recommend a default and explain when it fails. For each alternative, describe when a user needs to select it. Verify that switching estimators on a retained recording needs no new capture. Specify which complex values feed phase, impulse, export and later processing.

### Estimate coherence with response averaging off

[Issue #143](https://github.com/ForsakenHarmony/audio-toolkit/issues/143)

Part of [#114](https://github.com/ForsakenHarmony/audio-toolkit/issues/114). With response averaging off, show the latest magnitude and phase. Use enough observations to estimate coherence. [One observation gives unity wherever both spectra are nonzero](https://www.mathworks.com/help/signal/ref/mscohere.html), even for unrelated signals. Until enough evidence exists, mark coherence unavailable.

Compare three histories on identical samples. Test the response history alone, a separate fixed FIFO and a bounded time-weighted history. For the time-weighted case, end both estimates at the same sample. Reuse the response observations and weights when sufficient. Otherwise extend the history only as far back as needed per frequency. Give recent observations more weight and apply the same weights to the cross-spectrum and both power spectra before [normalizing](https://docs.scipy.org/doc/scipy/reference/generated/scipy.signal.coherence.html).

- Vary sample rate, window duration, hop and overlap. Include fixed FFTs and frequency-dependent windows. Measure how often unrelated signals appear coherent, how soon a stable response is usable and how quickly a change in polarity or delay registers. Report these by frequency.
- Test averaging off, short FIFO and LPF settings, weak bands, startup, manual reset, reference loss and gaps. Never carry contributions across a reset. Keep the extra samples and settings needed to reproduce coherence on an early capture.
- Use the [shared fixtures](milestone-3-tickets.md#a15-provide-deterministic-multichannel-live-audio-fixtures) to compare a narrow gap, a quiet usable feed, microphone noise, digital silence and a muted reference with residual noise. Vary noise level and interruption duration. Report false resets, missed losses and recovery time. Specify the level, frequency coverage and duration criteria for leaving gaps, resetting a whole measurement and resuming it. Describe ambiguous cases. Low coherence alone cannot establish reference loss.
- Recommend a minimum history, maximum age and weighting rule. Define when to show gaps, how to distinguish weak excitation and whether to report magnitude or magnitude-squared coherence. Document thresholds in the chosen scale.

#### Why overlap matters

The table shows how overlap affected [magnitude-squared coherence](https://docs.scipy.org/doc/scipy/reference/generated/scipy.signal.coherence.html) in a simulation of unrelated noise. Use these values to reproduce the experiment. Choose acceptance thresholds separately.

| Observations | Hop in samples | Unique audio span in samples | Mean estimate |
| ---: | ---: | ---: | ---: |
| 8 | 8 | 312 | 0.768 |
| 8 | 128 | 1,152 | 0.129 |
| 113 | 8 | 1,152 | 0.124 |

Each row uses the same 10,000 pairs of 1,152-sample uniform white noise sequences. Generate interleaved pairs in [−1, 1) with Mulberry32 seeded once at 42. End the last window at the final sample. Use a periodic 256-sample Hann window, DFT bin 17 and equal observation weights. Compute the squared magnitude of the summed cross-spectrum divided by the product of the summed powers for each trial, then average the estimates.
