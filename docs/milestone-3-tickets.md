# Milestone 3 tickets

Published under [#114](https://github.com/ForsakenHarmony/audio-toolkit/issues/114). The index links the 30 new Milestone 3 issues and the two follow-ups under Milestones 5 and 6. Use the local keys to find each ticket in these notes.

[Parent issue](#parent-issue-114) · [Work breakdown](#work-breakdown) · [Research](#research) · [Mixer feed](#3a-mixer-feed) · [Pink noise](#3b-pink-noise) · [Verification](#verification) · [Later milestones](#later-milestones)

## Parent issue 114

### Measure a live transfer function

Compare a live response with a saved measurement while tuning a loudspeaker. Watch magnitude, phase, coherence and impulse at one or more microphone positions. Capture a response before adjusting EQ and reproduce it offline.

### 3A. Measure with a mixer feed

Split the mixer feed before the system under test. Send one branch to the reference input and the other through the loudspeaker. Record the microphone and the reference on the same interface. The recorded feed sets time zero. Open only the input stream.

### 3B. Measure with pink noise

After 3A passes, send identical samples of continuous random pink noise to the selected outputs. Compare virtual and electrical references on the same microphone. Retain the outgoing stimulus and each measurement's original reference.

### Completion

- [ ] Run the [3A scenario](roadmap.md#milestone-3-measure-a-live-transfer-function) on hardware. Use two microphones with different reference delays. Mute their shared reference and verify recovery.
- [ ] Capture one measurement, then all running measurements. Save, quit and reopen without hardware. Inspect the saved results before requesting reanalysis. Compare FRD exports with compensation on and off. Complete V1 and V2 before integrating the generator.
- [ ] Run both 3B references on one microphone and use **Capture all**. Stop playback while monitoring continues. Reopen two independent measurements that share three signals. Reanalyze one and verify that both keep their original references.
- [ ] Link the automated and hardware evidence separately. Record the tested interfaces, backends, rates, tolerances and limitations. Track outstanding platform checks individually.

### Scope

Use the Measurement workspace. Keep its controls responsive during acquisition, analysis, device access and project I/O. Preserve every result the selected paths support, even for hidden plots. Give live captures and sweeps the same analysis and export options wherever their sources permit. Explain missing results.

Build on [#76](https://github.com/ForsakenHarmony/audio-toolkit/issues/76) and [ADR-0005](adr/0005-separate-input-collection-from-playback.md). Milestone 4 needs aligned inputs, a single calibration input and reusable plots. Electrical timing for generated sweeps belongs to #88, #97 and #98. Leave calibration and chart export to #115, advanced alignment to #116 and live comparisons with multi-microphone averages to #117. Fixed-duration noise measurements, automatic delay tracking and independent clocks remain outside this milestone.

## Work breakdown

### Existing tickets

- [#89 Monitor aligned inputs without playback](https://github.com/ForsakenHarmony/audio-toolkit/issues/89) owns the headless fake and CPAL path, ordered inputs, frame alignment, gaps, RMS and peak levels, native full-scale detection, device validation and release. Keep its single-input case for #94. A2 adds simultaneous users of that stream.
- [#102 Link wrapped phase to magnitude](https://github.com/ForsakenHarmony/audio-toolkit/issues/102) owns the shared phase tile, wrap crossings, missing values, mixed rates, cursor synchronization and restored plot settings. A6 supplies the live data.
- [#103 Display arrivals before time zero](https://github.com/ForsakenHarmony/audio-toolkit/issues/103) belongs to #115. Use its signed time axis in A9 so a negative residual remains visible in Milestone 3. The plot can start with synthetic data before Milestone 4 sweep loopback is available.

### Parallel work

- Start R1 through R7, A1, A15, A16 and #89 together. Share the first deterministic signals from A15 as soon as they exist. Research can proceed on sample arrays while the fake streams and desktop controls develop.
- Schedule #102 and #103 alongside 3A. Build A6 with sample results, A7 and A14 with sweeps, and A9 with signed synthetic impulses. Connect them to live results as those become available.
- Use the same in-memory examples of successful, pending and failed captures for A12 and A13. V1 and V2 verify offline reanalysis through the actual file workflow. Run these checks in parallel.
- Integrate B1 after both 3A checks pass. B2, B3 and B4 can then integrate independently. Only virtual loopback needs R7's timing decision. V3 combines all three paths.

### Issue index

The last column lists the direct prerequisites for completing each ticket. Begin fixture work earlier where indicated above. "None" means no other ticket is required. The research notes contain the full tickets for R3 through R5. F1 and F2 belong to later milestones.

| Key | GitHub | Local ticket | Direct prerequisites |
| --- | --- | --- | --- |
| R1 | [#140](https://github.com/ForsakenHarmony/audio-toolkit/issues/140) | [Choose frequency-dependent analysis windows for live tuning](#r1-choose-frequency-dependent-analysis-windows-for-live-tuning) | None |
| R2 | [#141](https://github.com/ForsakenHarmony/audio-toolkit/issues/141) | [Choose reproducible FIFO and low-pass averaging](#r2-choose-reproducible-fifo-and-low-pass-averaging) | None |
| R3 | [#142](https://github.com/ForsakenHarmony/audio-toolkit/issues/142) | [Compare live transfer function estimators before choosing a default](live-transfer-averaging.md#compare-live-transfer-function-estimators-before-choosing-a-default) | None |
| R4 | [#143](https://github.com/ForsakenHarmony/audio-toolkit/issues/143) | [Estimate coherence with response averaging off](live-transfer-averaging.md#estimate-coherence-with-response-averaging-off) | None |
| R5 | [#144](https://github.com/ForsakenHarmony/audio-toolkit/issues/144) | [Compare delay estimates for full-range loudspeakers and subwoofers](delay-finding.md#compare-delay-estimates-for-full-range-loudspeakers-and-subwoofers) | None |
| R6 | [#145](https://github.com/ForsakenHarmony/audio-toolkit/issues/145) | [Choose how to generate random pink noise with a 12 dB crest factor](#r6-choose-how-to-generate-random-pink-noise-with-a-12-db-crest-factor) | None |
| R7 | [#146](https://github.com/ForsakenHarmony/audio-toolkit/issues/146) | [Investigate virtual loopback synchronization across audio backends](#r7-investigate-virtual-loopback-synchronization-across-audio-backends) | None |
| A1 | [#147](https://github.com/ForsakenHarmony/audio-toolkit/issues/147) | [Configure named live measurements and a shared reference](#a1-configure-named-live-measurements-and-a-shared-reference) | [#77](https://github.com/ForsakenHarmony/audio-toolkit/issues/77), [#85](https://github.com/ForsakenHarmony/audio-toolkit/issues/85) |
| A2 | [#149](https://github.com/ForsakenHarmony/audio-toolkit/issues/149) | [Start and stop multiple measurements on one input stream](#a2-start-and-stop-multiple-measurements-on-one-input-stream) | [#89](https://github.com/ForsakenHarmony/audio-toolkit/issues/89), [A1](#a1-configure-named-live-measurements-and-a-shared-reference), [A15](#a15-provide-deterministic-multichannel-live-audio-fixtures), [A16](#a16-coordinate-concurrent-monitoring-and-playback-across-project-windows) |
| A3 | [#150](https://github.com/ForsakenHarmony/audio-toolkit/issues/150) | [Compute a continuous transfer function and impulse response](#a3-compute-a-continuous-transfer-function-and-impulse-response) | [R1](#r1-choose-frequency-dependent-analysis-windows-for-live-tuning), [R3](live-transfer-averaging.md#compare-live-transfer-function-estimators-before-choosing-a-default) |
| A4 | [#151](https://github.com/ForsakenHarmony/audio-toolkit/issues/151) | [Average live observations and report coherence through signal loss](#a4-average-live-observations-and-report-coherence-through-signal-loss) | [A3](#a3-compute-a-continuous-transfer-function-and-impulse-response), [R2](#r2-choose-reproducible-fifo-and-low-pass-averaging), [R4](live-transfer-averaging.md#estimate-coherence-with-response-averaging-off) |
| A5 | [#152](https://github.com/ForsakenHarmony/audio-toolkit/issues/152) | [Keep analysis running independently of the display](#a5-keep-analysis-running-independently-of-the-display) | [A2](#a2-start-and-stop-multiple-measurements-on-one-input-stream), [A4](#a4-average-live-observations-and-report-coherence-through-signal-loss) |
| A6 | [#153](https://github.com/ForsakenHarmony/audio-toolkit/issues/153) | [Tune live responses alongside sweeps in Measurement](#a6-tune-live-responses-alongside-sweeps-in-measurement) | [#102](https://github.com/ForsakenHarmony/audio-toolkit/issues/102), [A5](#a5-keep-analysis-running-independently-of-the-display) |
| A7 | [#154](https://github.com/ForsakenHarmony/audio-toolkit/issues/154) | [Apply signed reference delay to live and recorded measurements](#a7-apply-signed-reference-delay-to-live-and-recorded-measurements) | [A3](#a3-compute-a-continuous-transfer-function-and-impulse-response) |
| A8 | [#156](https://github.com/ForsakenHarmony/audio-toolkit/issues/156) | [Find and review delay for one or all measurements](#a8-find-and-review-delay-for-one-or-all-measurements) | [R5](delay-finding.md#compare-delay-estimates-for-full-range-loudspeakers-and-subwoofers), [A9](#a9-inspect-impulse-arrivals-in-absolute-and-relative-time) |
| A9 | [#155](https://github.com/ForsakenHarmony/audio-toolkit/issues/155) | [Inspect impulse arrivals in absolute and relative time](#a9-inspect-impulse-arrivals-in-absolute-and-relative-time) | [#103](https://github.com/ForsakenHarmony/audio-toolkit/issues/103), [A7](#a7-apply-signed-reference-delay-to-live-and-recorded-measurements) |
| A10 | [#157](https://github.com/ForsakenHarmony/audio-toolkit/issues/157) | [Capture the selected live measurement without interrupting monitoring](#a10-capture-the-selected-live-measurement-without-interrupting-monitoring) | [A6](#a6-tune-live-responses-alongside-sweeps-in-measurement), [A7](#a7-apply-signed-reference-delay-to-live-and-recorded-measurements) |
| A11 | [#158](https://github.com/ForsakenHarmony/audio-toolkit/issues/158) | [Capture all running measurements at one sample position](#a11-capture-all-running-measurements-at-one-sample-position) | [A10](#a10-capture-the-selected-live-measurement-without-interrupting-monitoring) |
| A12 | [#159](https://github.com/ForsakenHarmony/audio-toolkit/issues/159) | [Save live configurations and reopen captures offline](#a12-save-live-configurations-and-reopen-captures-offline) | [#80](https://github.com/ForsakenHarmony/audio-toolkit/issues/80), [#82](https://github.com/ForsakenHarmony/audio-toolkit/issues/82), [#83](https://github.com/ForsakenHarmony/audio-toolkit/issues/83), [A11](#a11-capture-all-running-measurements-at-one-sample-position) |
| A13 | [#160](https://github.com/ForsakenHarmony/audio-toolkit/issues/160) | [Reanalyze a live capture from its retained recording](#a13-reanalyze-a-live-capture-from-its-retained-recording) | [#79](https://github.com/ForsakenHarmony/audio-toolkit/issues/79), [A11](#a11-capture-all-running-measurements-at-one-sample-position) |
| A14 | [#161](https://github.com/ForsakenHarmony/audio-toolkit/issues/161) | [Export responses with or without reference delay compensation](#a14-export-responses-with-or-without-reference-delay-compensation) | [#105](https://github.com/ForsakenHarmony/audio-toolkit/issues/105), [A10](#a10-capture-the-selected-live-measurement-without-interrupting-monitoring) |
| A15 | [#139](https://github.com/ForsakenHarmony/audio-toolkit/issues/139) | [Provide deterministic multichannel live audio fixtures](#a15-provide-deterministic-multichannel-live-audio-fixtures) | None |
| A16 | [#148](https://github.com/ForsakenHarmony/audio-toolkit/issues/148) | [Coordinate concurrent monitoring and playback across project windows](#a16-coordinate-concurrent-monitoring-and-playback-across-project-windows) | [#81](https://github.com/ForsakenHarmony/audio-toolkit/issues/81) |
| V1 | [#162](https://github.com/ForsakenHarmony/audio-toolkit/issues/162) | [Exercise the live tuning workflow through desktop controls with fake audio](#v1-exercise-the-live-tuning-workflow-through-desktop-controls-with-fake-audio) | [A8](#a8-find-and-review-delay-for-one-or-all-measurements), [A12](#a12-save-live-configurations-and-reopen-captures-offline), [A13](#a13-reanalyze-a-live-capture-from-its-retained-recording), [A14](#a14-export-responses-with-or-without-reference-delay-compensation) |
| V2 | [#163](https://github.com/ForsakenHarmony/audio-toolkit/issues/163) | [Verify mixer-feed measurements on a physical interface](#v2-verify-mixer-feed-measurements-on-a-physical-interface) | [A8](#a8-find-and-review-delay-for-one-or-all-measurements), [A12](#a12-save-live-configurations-and-reopen-captures-offline), [A13](#a13-reanalyze-a-live-capture-from-its-retained-recording), [A14](#a14-export-responses-with-or-without-reference-delay-compensation) |
| B1 | [#164](https://github.com/ForsakenHarmony/audio-toolkit/issues/164) | [Run a pink-noise generator independently of monitoring](#b1-run-a-pink-noise-generator-independently-of-monitoring) | [R6](#r6-choose-how-to-generate-random-pink-noise-with-a-12-db-crest-factor), [V1](#v1-exercise-the-live-tuning-workflow-through-desktop-controls-with-fake-audio), [V2](#v2-verify-mixer-feed-measurements-on-a-physical-interface) |
| B2 | [#165](https://github.com/ForsakenHarmony/audio-toolkit/issues/165) | [Use the generated signal as a virtual loopback](#b2-use-the-generated-signal-as-a-virtual-loopback) | [R7](#r7-investigate-virtual-loopback-synchronization-across-audio-backends), [B1](#b1-run-a-pink-noise-generator-independently-of-monitoring) |
| B3 | [#166](https://github.com/ForsakenHarmony/audio-toolkit/issues/166) | [Use a recorded electrical loopback as the live reference](#b3-use-a-recorded-electrical-loopback-as-the-live-reference) | [B1](#b1-run-a-pink-noise-generator-independently-of-monitoring) |
| B4 | [#167](https://github.com/ForsakenHarmony/audio-toolkit/issues/167) | [Control playback and restore generator settings without starting audio](#b4-control-playback-and-restore-generator-settings-without-starting-audio) | [B1](#b1-run-a-pink-noise-generator-independently-of-monitoring) |
| V3 | [#168](https://github.com/ForsakenHarmony/audio-toolkit/issues/168) | [Verify both generator references from playback to offline replay](#v3-verify-both-generator-references-from-playback-to-offline-replay) | [B2](#b2-use-the-generated-signal-as-a-virtual-loopback), [B3](#b3-use-a-recorded-electrical-loopback-as-the-live-reference), [B4](#b4-control-playback-and-restore-generator-settings-without-starting-audio) |
| F1 | [#169](https://github.com/ForsakenHarmony/audio-toolkit/issues/169) | [Compare arrival times and refine delay searches around a crossover](#f1-compare-arrival-times-and-refine-delay-searches-around-a-crossover) | [A8](#a8-find-and-review-delay-for-one-or-all-measurements) |
| F2 | [#170](https://github.com/ForsakenHarmony/audio-toolkit/issues/170) | [Average simultaneous microphone positions while monitoring](#f2-average-simultaneous-microphone-positions-while-monitoring) | [A11](#a11-capture-all-running-measurements-at-one-sample-position), [#115](https://github.com/ForsakenHarmony/audio-toolkit/issues/115) |

## Research

Use the shared signals from A15 for R1 through R5. Record the fixture, sample rate, seed, sample ranges and settings with each comparison. Contribute new cases to the same collection. Publish results, tolerances and failure cases. Keep the conclusions separate from the product decisions already made in the [roadmap](roadmap.md#milestone-3-measure-a-live-transfer-function).

### R1. Choose frequency-dependent analysis windows for live tuning

Part of #114. Resolve narrow peaks in the bass while tracking treble adjustments with little delay.

- [ ] Compare multiple FFTs at different time scales with a separate window per frequency. Use a fixed FFT as a baseline. Vary window length and hop size. Report the resulting overlap. Keep analysis timing independent of redraws. See [the comparison of Smaart, Open Sound Meter and REW](live-transfer-averaging.md).
- [ ] Inject a known filter, short transients between updates, delayed paths and a step in gain. Report frequency resolution, missed transients, update latency, phase error, band boundaries, CPU and peak memory for one and several input pairs.
- [ ] Recommend a frequency grid, analysis cadence, window settings and numerical precision. Specify how to reproduce window positions offline at each supported rate. Include both live analysis and the dedicated impulse window. Preserve native frequency data for Milestone 4 calibration.

### R2. Choose reproducible FIFO and low-pass averaging

Part of #114. Measure how quickly each average responds to an EQ change. Check that the retained audio reproduces the captured response.

- [ ] Compare averaging off, an equal-weight first-in, first-out average, a finite time-weighted average and a recursive low-pass filter on the same input. Compare response to a gain step, recovery after reset, startup, noise reduction and resource cost. Include different hop sizes and frequency-dependent windows.
- [ ] Account for [all contributing audio](live-transfer-averaging.md#replay-implications-for-audio-toolkit). Test a capture after a long run, advance the live buffers, then reproduce it from the saved inputs and settings alone. A settling time does not establish a finite history.
- [ ] Recommend how to weight samples, how much history to keep and how to show the averaging depth and fill level. Show the effect on offline edits such as changing the reference delay. Keep averaging within a measurement separate from averaging measurements in Milestone 4.

### R6. Choose how to generate random pink noise with a 12 dB crest factor

Part of #114. Users set the long-term RMS level and need predictable peaks while tuning. Target a fixed 12 dB crest factor, the difference between sample peak and RMS level in decibels. Choose a method and set tolerances for the generator.

[Smaart LE 9.1, pages 51 to 53](https://www.rationalacoustics.de/download/smaart_le_v9.1_user_guide.pdf#page=51) references generator levels to full-scale peak and hard-limits noise to a 12 dB crest factor. [REW](https://www.roomeqwizard.com/help/help/html/siggen.html) sets RMS directly and warns that its random pink noise can clip above roughly −12 dBFS RMS when a full-scale sine reads −3.01 dBFS RMS. Verify the limits for our own generator.

- [ ] Compare hard limiting, soft limiting and generation with controlled peaks against unconstrained random pink noise at matched RMS. Use reproducible seeds, several project rates and different callback sizes. Keep the stimulus continuous and non-repeating over the test.
- [ ] Measure energy per octave, spectral error, RMS error, sample peaks and crest factor across short intervals and long runs. Quantify distortion introduced by peak control and check a known transfer function using the actual output as reference. Report CPU cost, memory and added latency.
- [ ] Verify that the proposed −60 to −18 dBFS RMS range preserves at least 6 dB of digital sample peak headroom. Check startup, a one-second fade, live gain changes and restarts. Explain how the chosen method bounds peaks even on runs longer than the fixtures. If −18 dBFS RMS cannot meet the ceiling, report the attainable maximum and required margin before integration.
- [ ] Recommend a method, measurement intervals and test tolerances. At −24 dBFS RMS a 12 dB crest factor gives a nominal −12 dBFS peak. Allow for variation in short meter readings. Leave user-configurable crest factor for later.

### R7. Investigate virtual loopback synchronization across audio backends

Part of #114. A microphone and an independently started generator can use the same interface while their callbacks have different time origins. Determine when the backend can map outgoing samples to the input timeline. Leave interface latency calibration to #115.

- [ ] Trace the signal from the outgoing copy through the output queue, interface and physical return to the recorded input. For each backend, identify what the timestamps describe, their origin and precision, and which delays remain in the measured result. Review the [existing sweep timing estimates](../crates/audio-toolkit-cpal/src/hardware/buffers.rs) before reusing them for continuous streams.
- [ ] Simulate known offsets, different callback lengths, jitter, gaps and missing or discontinuous timestamps. Start input first and output first. Restart each independently. Show when equal nominal rates still leave the offset unknown. Keep independent device clocks outside Milestone 3.
- [ ] Corroborate the estimates with repeated physical loopbacks on available backends. Report signed error against known simulated offsets, repeatability and drift over time in samples and milliseconds. Separate simulated results, hardware observations and untested backends. A physical return includes path delay.
- [ ] Recommend a mapping, acceptance tolerances, a way to detect lost alignment and conditions for resuming on fresh samples. Specify the timing evidence needed for offline replay. Demonstrate that unsupported alignment leaves the virtual result unavailable while valid physical references continue.

## 3A. Mixer feed

### A1. Configure named live measurements and a shared reference

Part of #114. Configure front, middle and rear microphones. Switch between a shared mixer feed and separate feeds without losing channel assignments.

- [ ] Give each live measurement a project identity, name, color, visibility, measurement input, reference assignment and reference delay. Allow reuse of a channel pair. Reject the same physical input in both roles within one pair.
- [ ] Default **Shared reference** on with one selector. Turning it off shows individual assignments. Toggle twice and verify both sets of choices survive. A shared reference leaves each delay independent.
- [ ] Keep a single set of live window, FFT, averaging and applicable estimator settings per project. Keep active jobs and selection outside project data. Use the existing source identities from #77 and portable routing descriptions from #85.
- [ ] In an in-memory project, change one delay, then a shared FFT setting. Verify the intended scope of each edit. Leave room for Milestone 4 calibration assignments per input.

### A2. Start and stop multiple measurements on one input stream

Part of #114. Start a second microphone without interrupting the first. Use the stream in #89, the routes in A1, the fixtures in A15 and the ownership rules in A16.

- [ ] Validate one interface, one sample clock and the project rate. Open a layout covering the configured channels, including stopped measurements. Read each required channel once and retain order, identity, levels, warnings, timestamps and discontinuities.
- [ ] Support individual start and stop plus **Start all** and **Stop all**. Close the input stream after the last measurement stops. Keep any active playback under the same project's control. Explain interruptions before applying a route that requires reopening.
- [ ] Give newly started or rerouted measurements fresh history. Verify a later start on the highest configured channel leaves the first measurement uninterrupted. Check two measurements using the same pair and independent stop, disconnect, close and release to another project.
- [ ] Use the same headless coordinator with fake and native audio. Exercise increasing channel counts and report resource limits without imposing a fixed microphone count. Keep #89's single-input calibration path usable in Milestone 4.

### A3. Compute a continuous transfer function and impulse response

Part of #114. Use the findings from R1 and R3. Start with aligned sample fixtures independent of the audio backend.

- [ ] Analyze measurement and reference signals in their assigned order. Default to frequency-dependent windows and offer fixed FFT sizes. Return a complex transfer estimate, magnitude and phase on the native frequency grid. Preserve the status of weak and missing bins.
- [ ] Compute a continuous impulse response with its own analysis window. Preserve it when hidden. Derive phase from the transfer estimate. Keep sample positions and timing reference with the results for offline reuse and Milestone 4 calibration.
- [ ] Recover known gain, polarity, delay and reflections at several sample rates. Swap the input roles, add equal delay to both paths, and vary callback boundaries. Check numerical tolerances from the research fixtures. A common shift must leave relative timing unchanged.
- [ ] Keep analysis independent of GPUI and CPAL. Use the same numerical path for streamed and retained inputs. Follow [ADR-0006](adr/0006-use-double-precision-for-offline-analysis.md) for recording and result precision.

### A4. Average live observations and report coherence through signal loss

Part of #114. Distinguish a quiet frequency band from an inconsistent response. Apply the averaging and coherence rules in R2 and R4 to the observations in A3.

- [ ] Offer Off, FIFO and LPF under the shared settings. Track actual contributions and fill state separately per measurement. Show coherence as soon as enough observations exist, even with response averaging off. Never present one observation as proof of perfect coherence.
- [ ] Use the reference level and duration criteria in R4. Leave gaps in weak bands while other bands update. Test a narrow spectral gap, a quiet usable reference, independent microphone noise, and a muted feed with residual noise. Low coherence alone must never trigger a reference reset. Record the observed condition without claiming a particular wiring fault.
- [ ] Reset affected averages and coherence after complete reference loss. A stream gap resets all measurements on that stream. Exclude windows spanning the interruption and resume with contiguous data. Provide **Reset averaging**.
- [ ] Mute one of two references, change gain and restore it. Check the other reference continues uninterrupted and the recovered result excludes the earlier gain. Repeat with a stream gap and manual reset. Keep validity and reset boundaries for subsequent replay and Milestone 4 analysis.

### A5. Keep analysis running independently of the display

Part of #114. Analyze the same samples whether the user drags a divider, hides a plot or saves the project. Connect the input stream in A2 to the analysis in A4.

- [ ] Run device access, analysis, reanalysis and project I/O off the UI thread. Keep allocations and UI work out of real-time callbacks. Publish complete results with matching samples, settings and diagnostics. Allow the UI to skip redraws without skipping observations.
- [ ] Keep a bounded history for each required signal. Cover the most recent 10 seconds of contiguous audio when available and extend it for any longer analysis requirement, including impulse, coherence and signed delay. Keep enough timing information to distinguish extra history from contributing samples.
- [ ] Recompute changed settings in the background from eligible audio since the last reset. Collect more only when needed. A late completion must not replace a newer configuration. Keep a stopped measurement's last valid result and source samples until restart, replacement or project close.
- [ ] Bound queued work as well as audio history. Stall a worker beyond that capacity. Keep acquisition, unaffected analyses and UI controls running. Report the affected sample interval, discard incomplete windows and reset affected histories before resuming on fresh contiguous samples. Distinguish an analysis overrun from missing input frames and skipped repaints.
- [ ] Compare identical runs with fast, slow and suspended redraws. Stall storage and analysis separately while exercising UI controls and Stop. Verify bounded memory on a long run. Preserve this separation when Milestone 4 adds calibration work.

### A6. Tune live responses alongside sweeps in Measurement

Part of #114. Build the layout with sample results. Connect the settings in A1, the live results in A5 and the phase plot in #102.

- [ ] Add a live tuning layout to Measurement. Reuse its project tree, Inspector and plots. Keep the separate Live mode for later monitoring. Follow [ADR-0001](adr/0001-share-desktop-components-with-the-demo.md) and [ADR-0002](adr/0002-separate-audio-units-from-display-scales.md) when sharing controls from the demo. Keep simulated behavior in the demo.
- [ ] Show routing and shared settings from A1 alongside input levels and **Clip** from #89. Include the individual and group controls in A2 and averaging status and reset in A4. Make stopped results clearly identifiable and available for capture.
- [ ] Show magnitude, wrapped phase, coherence and impulse. Identify each timing reference. Automatically overlay visible captures alongside existing traces. Use different line styles for live and captured traces of the same color. Keep visibility independent of monitoring.
- [ ] At both window sizes, change routing, start three measurements, hide one, dock a plot, change averaging and stop one. Check actual channel identities, meter warnings, plot cursor and the remaining running measurements. Preserve space for Milestone 4 calibrated readouts.

### A7. Apply signed reference delay to live and recorded measurements

Part of #114. Apply a common delay to preserve the timing difference between a main loudspeaker and a subwoofer. Start with sweep results and synthetic delays, then integrate A3.

- [ ] Accept signed fractional samples or milliseconds. Convert using the source rate and retain double-precision seconds. Support at least −1 to +1 second when audio permits. Explain any limits from missing history. Reset compensation to zero on request.
- [ ] Apply compensation in analysis and leave the recording and original timing reference intact. Report measured delay before compensation and residual delay after it. Keep the applied setting fixed until explicitly changed. Support both individual and common assignments.
- [ ] Test live measurements, saved inputs and sweeps with different rates and signs. An arrival at 17 ms with 12 ms applied has +5 ms residual. Applying the estimate sets 17 ms. A 7 ms arrival at the original 12 ms setting has −5 ms residual.
- [ ] Verify replay and reset without sample changes. Keep the timing reference distinct from the Milestone 4 electrical return and latency calibration.

### A8. Find and review delay for one or all measurements

Part of #114. Let the user review a proposed arrival before applying compensation. Use the method chosen in R5, the delay control in A7 and the impulse plot in A9.

- [ ] Run **Find delay** on live results, captures and sweeps wherever the audio permits. Search the full usable band by default. Allow a search within one octave around a chosen frequency. A search leaves compensation untouched.
- [ ] Mark plausible arrivals on the impulse plot. Allow manual selection, indicate ambiguity and explain insufficient evidence. Never claim that a stronger reflection is necessarily the direct arrival.
- [ ] **Find all** reviews running measurements together. Apply individual estimates, all reviewed estimates or one common delay. Preserve settings for unsuccessful searches. Keep the results usable with Milestone 4's recorded timing reference.
- [ ] Check the 80 Hz crossover, ambiguous tone, inverted polarity, strong reflection and unavailable-band fixtures from R5. Verify the applied value and residual through the controls. Leave automatic tracking out of scope.

### A9. Inspect impulse arrivals in absolute and relative time

Part of #114. Reuse #103 for the signed axis and A7 for compensation. Start with synthetic traces while live inputs and loopback sweeps develop.

- [ ] Offer Linear, Logarithmic and Envelope Time Curve on the same underlying impulse for sweeps, live measurements and captures. Change the view without changing analysis or the original impulse.
- [ ] **Absolute** uses the original timing reference. **Relative** uses each trace's compensated reference. Preserve negative arrivals, zoom, panning, cursor timing and overlays. Keep the signed axis usable for #97 in Milestone 4.
- [ ] For two traces at 12 and 17 ms with 12 ms compensation, verify 12 and 17 ms in Absolute and 0 and +5 ms in Relative. Increase one delay beyond its arrival and check the peak remains visible before zero at both window sizes.
- [ ] Switch all views, hide and restore the tile and verify the numerical results are unchanged. Check export invariance in the FRD export ticket.

### A10. Capture the selected live measurement without interrupting monitoring

Part of #114. Capture the response before adjusting EQ. Compare it with the live trace as the EQ changes. Keep the source identities defined in #77 and the reference delay from A7.

- [ ] **Capture live** takes the latest completed analysis result, even if a repaint is pending. For a mixer feed, keep only the selected microphone and reference. Exclude unrelated inputs on the shared stream. For electrical loopback, retain the generated stimulus too.
- [ ] Preserve the bounded audio from A5, including actual rate, channel identities, roles, timing, reference delay, native warnings, analysis version, settings, fill state, reset boundaries and contributing sample ranges. Include hidden results. Retain every result the selected path supports.
- [ ] Enable capture on the first valid response. Capture five observations into a 16-observation average and reproduce those five from the retained data after buffers advance. Repeat after stopping the measurement.
- [ ] With repaint suspended and the next analysis still running, capture the latest completed result. Delay storage beyond a full buffer turnover, change the FFT size and stop monitoring. Verify that the capture still contains the original result, settings, warnings and matching samples. A newer completion cannot replace them.
- [ ] Add the capture to **Measurements** with the live name and a numbered suffix. Copy color and visibility once. Reveal the new row without changing selection. Capture **Front** twice without reselecting it and verify **Front 1** and **Front 2** appear even if the folder was collapsed.
- [ ] Overlay a visible capture immediately using the captured line style from A6. Preserve existing overlays. Change live settings, then rename, recolor or hide the capture. Verify independent results and display choices. Keep direct sources available for Milestone 4 averages.

### A11. Capture all running measurements at one sample position

Part of #114. Capture the same moment across all running microphone positions. Reuse the single capture in A10.

- [ ] Include all running measurements, even hidden ones, and exclude stopped ones. Select a common input sample position and finish outstanding analysis asynchronously. Different start times, reference delays and observation counts remain valid.
- [ ] Fix membership, routes, settings and required audio ranges at the command's sample position. Include the extra history for signed delays and different window lengths. Stall a worker, change one delay, stop a member and start another while buffers advance. Verify each pending result uses the original membership and sample ranges. Keep later live edits intact.
- [ ] Create one independent project measurement per running configuration, even when two use the same input. Give each its own identity, source link, roles, settings, warnings and outcome. Store each required signal once in a shared recording.
- [ ] Create a new ordinary project folder for each action, using an available numbered name such as **Capture 1**. Copy each live name without a suffix, along with its color and visibility. Reveal the new entries without changing selection, including when a worker finishes late. Overlay visible results and preserve earlier traces.
- [ ] Rename the folder. Select, rename, move and hide one measurement individually. Verify the others keep their own names, visibility, references and results. Moving a measurement leaves its recording link intact.
- [ ] Extend [removal and undo](../crates/audio-toolkit-project/src/removal.rs) to shared live recordings. Delete one measurement and reanalyze a sibling from the same samples. Undo and check original identities and links. Delete the final user of the recording and undo that deletion too. Preserve audio needed by remaining measurements or undo history.
- [ ] If one result fails, preserve the available samples and other results. Identify the affected measurement and reason. Offer a retry when the retained data permits one. Never substitute an earlier valid result for the requested moment.
- [ ] Use three microphones and two references. Delay one worker and verify five distinct channels with the shared reference stored once. Repeat with a muted reference, then with one stopped measurement and a hidden running trace. Compare actual sample positions and membership after replay.

### A12. Save live configurations and reopen captures offline

Part of #114. Extend the project workflow from #79, #80, #82, #83 and #85. Use the same in-memory recordings as the offline reanalysis tests. Include the shared recording in A11.

- [ ] Persist each named configuration, common and individual reference choices, colors, visibility, shared analysis settings, reference delays and routing preferences. Restore the selected channels when verified. Report unavailable or ambiguous routes without silently changing devices. Reopen stopped without starting audio or analysis.
- [ ] Save and reopen after renaming a capture folder, moving one measurement and editing its color. Verify names, folder membership, colors and visibility survive independently of the live configurations. Keep the distinction between live and captured traces.
- [ ] Round-trip exact samples, settings, native results including coherence and impulse, validity, warnings, versions, identities and links. Store each recording once and restore every measurement that uses it. Exclude active jobs, device handles and uncaptured monitoring buffers. Follow [ADR-0007](adr/0007-save-projects-in-redb.md) for version changes, validation and compatibility.
- [ ] Save while monitoring continues. Mark captures that finish after the saved revision as unsaved. Protect the completed shared recording before outstanding analyses finish. Recover after one result succeeds while another is pending or failed. Delete one sibling, save and reopen, then verify every surviving link and sample. Reopen an older sweep-only project and reject malformed live ranges without replacing the open project.
- [ ] Test with missing hardware, reordered devices and mixed recording rates. Compare exact values before explicit analysis. Keep the metadata needed to add calibration and recorded sweep references in Milestone 4.

### A13. Reanalyze a live capture from its retained recording

Part of #114. Change reference delay or FFT size offline without resuming monitoring. Extend #79 with the shared recordings in A11. Use the in-memory fixtures in A12.

- [ ] On explicit request, reproduce the saved result using its version, settings and contributing audio. Check magnitude, phase, coherence, impulse and delay against the research tolerances. Include an early capture, a stopped measurement, a reset and all supported window and averaging modes.
- [ ] Recompute changed settings using available extra audio. Explain when the requested analysis needs unavailable samples or an unsupported algorithm. Preserve the previous successful result on failure or cancellation.
- [ ] Keep each captured measurement's measured signal and reference fixed. Allow changes to reference delay without offering a different input or virtual reference from the recording. Apply the same rule to retries. Defer offline reference reassignment and creating alternate measurements from unused channels.
- [ ] Reanalyze one member of a shared recording at its recorded rate without an interface. Verify its siblings, original samples, warnings and source identities remain unchanged. Repeat this check after reopening in both desktop and hardware tests.
- [ ] Keep this workflow focused on one measurement. #96 owns calibration changes, selection-wide edits and creating additional results in Milestone 4.

### A14. Export responses with or without reference delay compensation

Part of #114. Extend #105 using existing sweeps and synthetic results first. Integrate with A7 and A10 to share a captured response without changing the saved analysis.

- [ ] Default to the analyzed response with compensation applied. Offer an explicit uncompensated export. Identify the timing reference, reference delay, whether compensation was applied and the units. Keep the original sweep convention when compensation is zero.
- [ ] Preserve the [FRD format](sweep-analysis.md#frd-export), native frequencies, relative gain, signed phase, precision and treatment of unusable bins. Never imply absolute SPL. Leave calibrated levels to #101.
- [ ] Use a synthetic 250 Hz point with 1 ms delay and 1 ms compensation. Verify 0° by default and −90° uncompensated. Repeat with a known 1 ms path in fake sweeps and live captures. At each usable native frequency `f` in Hz, expect 0° compensated and `−0.36 × f` degrees uncompensated, modulo 360° within fixture tolerances. Inspect both source types and headers in VituixCAD.
- [ ] Export a completed capture while monitoring continues. Exercise overwrite confirmation, cancellation and write failure. The [existing export prompts](../crates/audio-toolkit-gui/src/measurement/project/export.rs) must resolve without waiting for monitoring to stop. Retain the chosen result even if selection changes. Keep **Stop** accessible and preserve the previous file on failure.
- [ ] Compare files after changing zoom, wrap, visibility, impulse representation and time axis. Each export mode must be invariant to those display changes and leave the stored measurement unchanged. Check loopback metadata during generator verification.

### A15. Provide deterministic multichannel live audio fixtures

Part of #114. Give research, headless analysis and desktop tests the same repeatable signals. Supply sample arrays first, then drive the fake input and output paths with them. Keep fixtures independent of GPUI and native audio hardware.

- [ ] Use the same seeded signals for windowing, averaging, transfer estimates, coherence and delay tests. Include known filters, polarity, fractional delays, reflections, a pure 1 ms delay, a band-limited path and ambiguous tones. Record expected channel identities, sample positions, gain changes and mute intervals. Replaying a seed at the same rate must reproduce the samples across callback sizes.
- [ ] Extend the [fake desktop setup](../crates/audio-toolkit-gui/src/capture/fake.rs) with at least five inputs and three outputs. Feed three microphones from two independently controllable external references, two microphones sharing one feed. Run this case without opening playback. Preserve the existing sweep fixtures and the single calibration input needed in Milestone 4.
- [ ] Schedule mutes, residual noise, gain steps, full-scale input samples, gaps and restarts by frame. Let tests pause an analysis worker or storage independently of sample delivery. Vary callback lengths and start positions without relying on wall-clock sleeps.
- [ ] Provide a known return path for generated audio on nonadjacent outputs 1 and 3. Record the samples on each output. Verify silence on output 2. Verify routing against the expected wiring even when a test selects the wrong channel. Reuse this fixture for generator verification after 3A passes.

### A16. Coordinate concurrent monitoring and playback across project windows

Part of #114. Extend [project audio ownership](../crates/audio-toolkit-gui/src/measurement/audio_access.rs) from #81. The owning project can monitor inputs and play noise independently. A second project can inspect and edit results throughout.

- [ ] Exercise the ownership rules with simulated starts and completions in 3A. Allow the same project to start either direction first. Keep sweeps exclusive in both directions. Block competing projects and hardware scans that interfere with active streams. Keep backend handles and running operations outside project data.
- [ ] Stop either operation while the other continues. Preserve ownership until the last active stream finishes closing. Test a failed second start, a late completion, disconnect, project close and quit. Ignore late completions after another project acquires audio.
- [ ] Switch focus between two windows. Verify commands and completions stay with the correct project. Check that the other project can take ownership after release. Preserve the input-only calibration case for Milestone 4.
- [ ] Distinguish finite sweep waits from continuous monitoring in [dialog handling](../crates/audio-toolkit-gui/src/measurement/project/export/prompt.rs). Keep **Stop** reachable. Test export during monitoring. Repeat the two-window checks with the generator controls in 3B.

## 3B. Pink noise

Milestone 3 covers full-range random pink noise. Defer adjustable frequency limits, periodic signals, independent generators and per-output processing.

### B1. Run a pink-noise generator independently of monitoring

Part of #114. After both 3A checks pass, use the generator to measure a system without a mixer feed. Follow [ADR-0005](adr/0005-separate-input-collection-from-playback.md).

- [ ] Generate continuous full-range random pink noise once. Send identical, sample-aligned copies to all selected outputs on one interface. Support output-only operation with fake and native audio. Share channel selection, validation, copying and silencing of unselected outputs with the future [multi-output sweep in #87](https://github.com/ForsakenHarmony/audio-toolkit/issues/87). Validate every route and the project rate before starting.
- [ ] Use R6 to meet the 12 dB crest factor target and enforce a −6 dBFS sample peak ceiling. Check the −60, −24 and −18 dBFS RMS targets. Fade from silence to the requested RMS level over one second on every start. Smooth subsequent gain changes. Verify the ceiling across transitions and test immediate stop during a fade.
- [ ] Reject changes to output routing during playback. Preserve running averages and coherence across level adjustments while the reference remains usable. Keep the outgoing samples and the sample positions of level changes for capture. Apply the usual reset rules on reference loss or gaps.
- [ ] Select outputs 1 and 3. Compare their samples across callback boundaries, verify silence on output 2 and check approximately equal energy per octave over a documented test band and duration. Record the test tolerances and repeat at multiple project rates.
- [ ] Start and stop playback during input monitoring. Check that inputs and meters keep running after playback stops. Reference-dependent analyses follow the same loss and recovery rules as external feeds.
- [ ] Keep generator work off the UI thread. Retain the exact outgoing samples, routing and timing once for both loopback paths. Apply the ownership rules in A16 to playback. Enforce sweep exclusivity in the headless coordinator.

### B2. Use the generated signal as a virtual loopback

Part of #114. Use the timing method in R7 to align playback in B1 with the microphone input. Reuse the 3A analysis and capture path. Send the generator to the system and connect the microphone to the same interface. No physical reference cable is required.

- [ ] Offer virtual loopback in shared and individual live reference selectors. Run two measurements on the same microphone, one with virtual loopback and one with a physical reference. Toggle **Shared reference** on and off and verify both assignments return. Restore them after reopening with playback stopped.
- [ ] Extend the [live source](../crates/audio-toolkit-project/src/lib.rs) to distinguish generated playback from a device input explicitly. Round-trip a virtual reference and a physical input numbered zero in the same recording. Verify reanalysis uses each measurement's original reference.
- [ ] With playback off, start input monitoring and show microphone activity. Leave the reference meter empty at −∞ dBFS without a separate status message. Keep playback off and transfer results unavailable until usable reference audio arrives. Start analysis automatically on fresh data.
- [ ] Use a copy of the exact outgoing signal after level and routing changes, before it reaches the device. Preserve its relationship to the microphone samples across independent starts, gaps and restarts. Matching rates or block sizes alone cannot establish synchronization.
- [ ] Identify virtual loopback as the timing reference. Report that measured delay can include computer and interface latency. Use the error limits and replay metadata in R7. When alignment cannot be established, explain why the virtual result is unavailable and keep valid physical references running.
- [ ] Exercise different callback sizes and start orders, intermittent playback and known simulated delay. Compare the saved reference with actual output samples. Reopen offline, repeat the analysis and check the FRD header. Preserve the distinction from Milestone 4 interface latency calibration.

### B3. Use a recorded electrical loopback as the live reference

Part of #114. Route a physical copy of the interface output back to an input while the system drives the loudspeaker. Reuse the input pair, analysis and capture behavior in 3A. Label the electrical timing reference and retain the generated stimulus in B1. The two recorded inputs establish timing independently of virtual alignment.

- [ ] Let the recorded return set time zero. Identify its device and channel. Use the return samples for the reference even when the source signal originated inside Audio Toolkit.
- [ ] Inject a common delay in both paths and verify the relative delay stays fixed. Disconnect the return while the generator continues. Apply the signal criteria in A4, keep the electrical reference selected and recover on fresh audio.
- [ ] **Capture live** on the electrical measurement retains the microphone, recorded return and exact outgoing stimulus, even when no measurement uses virtual loopback. Keep the sample timing, output routes and level changes. Store one copy of the stimulus across identical outputs.
- [ ] Reopen and reproduce the result from the microphone and electrical return. Preserve the generated stimulus without offering it as an alternate reference. Verify timing, warnings and FRD metadata. Leave electrical timing for generated sweeps to #88, #97 and #98.

### B4. Control playback and restore generator settings without starting audio

Part of #114. Keep the test signal playing while the user changes microphones. Let the user silence it even with the generator panel hidden. Connect playback in B1 to the saved settings in A12.

- [ ] Choose one or more outputs in Measurement. **Start all** and **Stop all** change only monitoring. Starting and stopping playback leaves monitoring unchanged. Keep a visible generator stop action and a shortcut to silence playback immediately. Test with the panel hidden and analysis busy.
- [ ] Set the target from −60 to −18 dBFS RMS with a new-project default of −24 dBFS RMS, subject to R6 confirming the upper limit. Show measured RMS and sample peak from the outgoing signal. Verify a full-scale sine fixture reads −3.01 dBFS RMS and 0 dBFS peak. Keep sweep playback peak independent.
- [ ] Allow live level adjustment and disable output routing changes until playback stops. Restore the saved target on reopen. Check that the first explicit start fades up to that target.
- [ ] Explain which operations must stop before **Capture sweep** is available. Exercise generator only, monitoring only and both. Preserve live configuration and captures through a completed sweep and a cancellation.
- [ ] Save the signal type, level and output assignments. Close with both operations running and verify release of input and output. Reopen stopped, first with the routes available and then with one missing. Identify the missing route and preserve the original choices. Never substitute an output or resume playback on reconnect.

## Verification

### V1. Exercise the live tuning workflow through desktop controls with fake audio

Part of #114. Build on the desktop regression in #110. Run the 3A workflow on macOS, Windows and Linux without audio hardware. Use the [minimum and default window sizes](../crates/audio-toolkit-shell/src/window.rs), currently 1000 × 610 and 1440 × 900.

- [ ] Select a non-default project rate and configure the three microphones and two references in A15. Verify actual input and reference roles. Cover shared and separate references, a hidden trace, different delays, a reset, a stopped measurement and a reference interruption.
- [ ] Find and apply delay. Capture a response before an EQ change and compare it with the updated live trace. Capture all, including a partial failure. Check commands while panels are hidden and analysis and storage are delayed.
- [ ] Repeat each capture action without reselecting the live measurement. Verify numbered single captures in **Measurements** and separate **Capture 1** and **Capture 2** folders with the original live names. Verify unchanged selection, preserved overlays, distinct line styles and a hidden trace that appears in the tree but stays off the plot.
- [ ] Export during monitoring and exercise overwrite confirmation. Delete and undo one member of a shared recording. Save, quit and reopen offline. Compare exact stored values before explicit reanalysis. Change one delay, verify sibling independence and inspect both FRD modes. Confirm acquisition never opened an output.
- [ ] Report reproducible failures, numerical tolerances and CI evidence on #114. Keep the fixtures usable for Milestone 4's calibrated workflow.

### V2. Verify mixer-feed measurements on a physical interface

Part of #114. Exercise 3A separately from the fake-audio checks. Record backend, interface, sample rate, channel map, test signal, tolerances and outcomes.

- [ ] Split a mixer feed upstream of the system, route one branch to the reference input and measure the loudspeaker with the other input. Confirm input-only operation and correct meter activity. Check per-channel full-scale warnings separately from stream failures.
- [ ] Find delay, apply it, capture, change system EQ and compare the two responses. Mute and restore the reference. Verify recovery excludes the previous average. Compare compensated and uncompensated FRD exports from the capture.
- [ ] Add a second microphone, set different reference delays and use **Capture all**. Disconnect the interface after saving. Reproduce both responses offline and change one independently. Verify release to a second project.
- [ ] Link physical evidence to #114. Distinguish tested backends from pending ones. Keep calibration and two-input sweep validation with #109.

### V3. Verify both generator references from playback to offline replay

Part of #114. Repeat the mixer-feed comparison with the generator and both loopback paths. Run deterministic tests and record hardware evidence separately.

- [ ] Test standalone generation, then start monitoring and playback in either order. Run virtual and electrical references simultaneously on one microphone. Document the signal path and timing origin for each. Check the tolerances in R7 on supported backends. Simulate loss of timestamp alignment and verify that the electrical result continues. Restore alignment, disconnect the return and check that only the electrical measurement loses its reference.
- [ ] In two project windows, start monitoring and playback in the first. Stop monitoring first, then repeat with playback stopping first. Verify the second project can only acquire audio once both streams close. Repeat with a failed start and a delayed close. Check that the silence shortcut stays available during export.
- [ ] Change generator level during a partially filled average. Check the actual output against the meters, retain the transition in the capture and reproduce the result offline. Verify the observation count continues through the change. Repeat with **Reset averaging** and check only later observations contribute.
- [ ] Drive the system and electrical return from two selected outputs. Stop all measurements while noise continues, restart monitoring and silence playback with the controls hidden. Verify input monitoring continues. Test reference loss and recovery, different stream start times and a playback restart. Report backend-specific timing limits.
- [ ] Restore the return and use **Capture all**. Verify two measurement identities at one sample position and one recording with three signals stored once each. Reopen offline and reproduce both results. Change one delay, reanalyze that measurement and check the other result stays unchanged. Confirm each FRD identifies its original reference and its own compensation. Record evidence on #114 separately from Milestone 4 loopback calibration.

## Later milestones

### F1. Compare arrival times and refine delay searches around a crossover

Part of [#116](https://github.com/ForsakenHarmony/audio-toolkit/issues/116). Extend A8 after the Milestone 3 full-band and single-octave searches are available.

- [ ] Set independent upper and lower frequency limits, use presets and restrict the time search to isolate arrivals. Offer alternative methods where R5 demonstrates a distinct benefit.
- [ ] Compare arrivals against a chosen reference measurement. Preserve the original timing relationship and preview how changing delay affects the combined response near crossover.
- [ ] Verify with main and sub measurements from one microphone using a common timing reference and fixed reference delay. Compare with both sources playing, then repeat with reversed polarity.

### F2. Average simultaneous microphone positions while monitoring

Part of [#117](https://github.com/ForsakenHarmony/audio-toolkit/issues/117). Build on simultaneous measurements from #114 and the averages from #115.

- [ ] Compare at least two positions using one reference. Keep each individual response alongside the average. Changing temporal averaging within a measurement remains a separate operation.
- [ ] Preserve the direct sources and their own timing and calibration information. Verify the level display identifies which inputs have valid SPL calibration. Track the real-time analyzer, spectrograms and continuous level monitoring separately under #117.
