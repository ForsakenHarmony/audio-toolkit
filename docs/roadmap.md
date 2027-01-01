# Audio Toolkit roadmap

The first three milestones take a system engineer from a single sweep to a live transfer function (TF). A microphone and a mixer feed on one audio interface are enough to start tuning a system while it runs.

1. [Capture a response](#milestone-1-capture-a-response)
2. [Save, reopen and export measurements](#milestone-2-save-reopen-and-export-measurements)
3. [Measure a live transfer function](#milestone-3-measure-a-live-transfer-function)
4. [Calibrate and compare measurements](#milestone-4-calibrate-and-compare-measurements)
5. [Predict and verify alignment](#milestone-5-predict-and-verify-alignment)
6. [Monitor levels and multiple positions](#milestone-6-monitor-levels-and-multiple-positions)
7. [Measure directivity](#milestone-7-measure-directivity)
8. [Measure decay and distortion](#milestone-8-measure-decay-and-distortion)
9. [Design and deploy DSP configurations](#milestone-9-design-and-deploy-dsp-configurations)

## The first sweep

In the Capture panel, choose an input and output on the same audio interface. Set the project sample rate and playback level, then choose **Capture sweep**. The app plays a logarithmic sweep and records the response. Select the measurement in the project tree to inspect its impulse and magnitude traces.

The [glossary](../GLOSSARY.md) calls the action **Capture** and the original samples a **Recording**. Milestone 1 offers one sweep at a time. Later, users can choose the stimulus and duration separately. For instance, pink noise can run for a fixed time or continuously.

## Planning rules

Order milestones by what users need and which work depends on earlier changes. Leave dates out. Plan the current milestone and the next in detail. Later milestones can change. Keep unscheduled work in the [idea pool](ideas.md).

For each milestone, describe what the user can do, what we plan to build or defer, and what the next milestone needs. Include automated checks, manual hardware checks and a completion scenario. The milestone ends when the scenario works, even if some tickets remain open.

## Engineering constraints

### Audio and analysis

- Run acquisition and analysis without GPUI. The UI calls the same coordinator for CPAL and deterministic fake audio.
- Keep the UI responsive during capture, analysis, device access and project I/O. Run this work off the UI thread. Analysis advances with incoming audio, independently of repaint timing. The UI reads complete results without waiting and can skip intermediate redraws. A slow or hidden view must never stall analysis or change the result.
- Choose inputs, generated output and reference signals independently for each [audio workflow](adr/0005-separate-input-collection-from-playback.md#audio-workflows).
- Only CPAL calls platform audio APIs. Check device formats, sample rates, channel layouts and buffer support before opening streams.
- Keep real-time callbacks independent of GPUI and UI state. Keep backend handles and stream types out of projects, recordings and measurements.
- Keep real-time buffers, generated samples and recordings in `f32`. Use [double precision for offline analysis and derived measurement data](adr/0006-use-double-precision-for-offline-analysis.md). Narrow results only where a rendering API requires `f32`.

### Recordings and sample rates

- Collect as much information as the selected signal path and capture duration allow. Preserve the original signals, timing, settings and diagnostics even when their plots are hidden. Give live captures and one-time measurements the same analysis and export options wherever the data supports them. Omit a result only when the measurement cannot establish it, and explain what is missing.
- Every device used by a workflow must support the project sample rate. A sweep requires both input and output. Changing the rate affects only new recordings. Show the rate once and mark recordings that differ.
- Never resample silently. If an operation requires matching rates, reject mismatched inputs until the user can resample explicitly without overwriting the originals.
- Store the actual sample rate, sample counts and any stream timestamps with each recording. DSP reads them from the recording. Preserve each input's device, channel index and description. Keep channel roles and the measurement path with the analysis.
- Preserve the original samples and metadata [even if analysis fails](adr/0003-retain-recordings-independently-of-analysis.md). Measurements retain links to their sources, including other measurements.

### Project organization

Users can mix item types in project folders. Moving an item leaves its inputs and dependent results unchanged. A measurement can store its horizontal and vertical angles, distance, position name and loudspeaker or driver identity. These details stay with it when you rename or move it.

Build only what the current milestone needs. In each ticket, identify any requirement from the next milestone that affects the design.

## Milestone 1: Capture a response

### User outcome

Measure one loudspeaker, inspect its uncalibrated relative response and see warnings about possible input clipping or stream failures.

### Included work

#### Set up the sweep

- Open Measurement with an empty, unsaved project. Keep the [simulated workspace in the separate demo](adr/0001-share-desktop-components-with-the-demo.md).
- Follow the operating system’s [DPI scaling on each display](https://github.com/ForsakenHarmony/audio-toolkit/issues/64), including fractional scales. Update controls, meters and plots when the window moves between displays.
- Choose the host, devices and project sample rate in **Audio setup**. Open it from the title bar or the device shortcut in the Capture panel.
- Put the sweep’s input and output channel choices, stimulus settings, level meters and **Capture sweep** in the Capture panel.
- List hosts and devices through CPAL. Target CoreAudio on macOS, WASAPI on Windows and both [native PipeWire](https://github.com/ForsakenHarmony/audio-toolkit/issues/65) and direct ALSA hardware on Linux.
- Show **Audio device** for a shared device or **Input device** and **Output device** for separate entries. Require one input and one output channel on the same physical interface, both at the project sample rate.

#### Play and record

- Play a logarithmic sweep and record the selected input for the full acquisition. Keep the stimulus, device identity, channel selection and stream configuration with the samples and timing data.
- Show playback and input sample peaks in dBFS with the [shared audio controls and units](adr/0002-separate-audio-units-from-display-scales.md). When a native input sample reaches full scale, light **Clip** on that input meter and keep **Possible input clipping** with the recording. Report stream failures separately.
- Keep progress and **Stop** visible even when the panel is hidden. Stop ends playback and recording and discards incomplete samples. Once the coordinator enters [`Finishing`](adr/0003-retain-recordings-independently-of-analysis.md), Stop leaves the recording intact.

#### Inspect the measurement

- Keep each completed recording in memory until the project closes. Analyze it against the generated sweep to produce one measurement with impulse and magnitude traces.
- Label timing as uncalibrated. The delay can include computer and interface latency.
- Show one tree item per completed sweep. Its Inspector shows the recording, metadata and warnings. If analysis fails, let the user preview the recorded input. Offer **Retry analysis** only when a new attempt can succeed with the same samples. Update the same item without replaying the sweep.
- If the response ran past the end of the recording, explain that the missing samples require a new sweep with a longer tail. Keep the original item and its warnings.

### Deferred

- Saving and reopening projects
- Microphone and interface calibration
- Absolute SPL
- Phase and group delay
- Processing and derived measurements
- Simultaneous multi-input capture, including a separate electrical timing reference
- Selectable virtual loopback and continuous transfer functions
- Multiple physical audio interfaces in one acquisition
- ASIO and JACK
- Resampling
- Clock drift and dropout simulation

### What the next milestone needs

Allow projects to add calibration metadata and traces without changing recordings. When we add saving, include a format version so we can migrate older projects.

### Automated checks

- Compile the application and run tests on macOS, Windows, and Linux from the first headless workflow onward.
- Test sweep generation with known parameters.
- Recover known gain, delay, and impulse responses through a deterministic fake transport.
- Verify that changing the recording lead-in leaves the recovered delay relative to the generated sweep unchanged.
- Before hardware acceptance, [test noisy and bandwidth-limited recordings](https://github.com/ForsakenHarmony/audio-toolkit/issues/27) at 44.1, 48, 96 and 192 kHz. Check false arrivals, peak timing and in-band magnitude against documented tolerances. Distinguish known truncation from an uncertain hardware return.
- Test levels, possible clipping, cancellation and stream failures with fake audio before enabling hardware playback. Verify that native full-scale detection survives conversion rounding. Test that Stop can cancel capture before `Finishing` and preserves the recording during stream cleanup.
- Hide the Capture panel during a fake sweep and verify that progress remains visible and **Stop** still cancels the sweep.
- Force an analysis error after recording completes. Verify that retrying uses the original samples, preserves warnings and produces traces on the same tree item without opening audio streams again.
- Produce repeatable impulse and magnitude results from fixed samples.
- Exercise the acquisition coordinator without GPUI or audio hardware.

### Manual hardware checks

At the minimum and default window sizes, move the window between displays with different DPI settings. Include a fractional scale such as 125%. Check that labels stay readable, menus stay anchored and the plot cursor tracks the pointer.

Run the sweep checks separately on CoreAudio, WASAPI, PipeWire and ALSA.

1. Identify the input and output channels of one audio interface.
2. Select a supported project sample rate.
3. Start a sweep, hide the Capture panel and confirm that **Stop** ends playback and recording. Then run a complete sweep.
4. Confirm that meters track the signal. Check that **Clip** identifies the affected input and **Possible input clipping** remains in the Inspector after you clear the indicator.
5. For a direct loopback test, route the interface output back to the selected input in place of the microphone. Confirm a dominant impulse and a magnitude response within the tolerance documented for the test interface and sample rate.
6. Disconnect or invalidate the stream and confirm that the application reports the failure.

For the [PipeWire loopback check](https://github.com/ForsakenHarmony/audio-toolkit/issues/66), inspect the graph during capture. Verify that both streams use the selected channels on the same interface at the project sample rate without resampling. Change the default device and confirm that the sweep stays on the selected interface.

A native backend counts as supported only after its automated and manual checks pass. Record the interface, sample rate, tolerance and outcome separately for each backend.

### Completion scenario

Run a sweep on one verified native backend. Check that the app shows the configuration, impulse and magnitude traces, and any warnings about possible input clipping or stream errors. The same headless workflow must pass with fake audio on macOS, Windows and Linux in CI.

Once CI passes on all three platforms and one backend passes the hardware checks, work on Milestone 2 can proceed. Track the other backends separately.

## Milestone 2: Save, reopen and export measurements

### User outcome

Take a sweep, quit Audio Toolkit and return to the original recording and its analysis. Share the response with someone who uses another tool.

### Included work

- Save a versioned project with its recordings, measurements, traces and source links. Keep the acquisition settings, metadata, warnings and analysis parameters needed to reproduce each measurement. Preserve recordings even when analysis failed.
- Mark recordings that differ from the project sample rate. Allow frequency plots to compare recordings at different rates. If an operation would combine their sample buffers, reject it and name both recordings and rates.
- Export frequency, magnitude, phase, units and measurement metadata in one text format. Use the [measured transfer function](sweep-analysis.md#measured-transfer-function) and identify the generated sweep as the timing reference. Phase includes uncalibrated path delay. Display settings never change the exported values.

### Deferred

- Continuous analysis and a second input until Milestone 3
- Calibration, windowing and chart export until Milestone 4
- Processing chains, broad format import, explicit resampling and general undo and redo
- ASIO and JACK support unless needed to complete native platform validation

### What the next milestone needs

Keep channel identities and aligned samples with the recording. Save channel roles, the timing reference and analysis settings with the measurement. A live capture will need to reopen with two recorded inputs and no generated sweep.

### Automated checks

- Round-trip projects without changing samples, metadata, warnings or relationships. Include a recording whose analysis failed.
- Recompute fixed measurements after reopening a project without an audio device.
- Detect sample-rate conflicts only for operations that require matching rates.
- Check data exports against documented fixtures. Change the plot zoom and confirm that the exported data stays the same.

### Manual hardware checks

- Capture two sweeps at a non-default project rate. Change the project rate and capture a third sweep. Verify the rate stored in each recording.
- Save, quit, disconnect the interface and reopen the project. Compare measurements from recordings with matching and differing sample rates.
- Export a response and inspect the values, units and timing reference outside Audio Toolkit.

### Completion scenario

Reopen a saved project with the interface disconnected. Check that the measurement still links to its recording and that impulse, magnitude and phase recompute within the analysis test tolerances. Check for a sample rate mismatch marker without repeated labels on every trace. Export the response.

## Milestone 3: Measure a live transfer function

[Track Milestone 3 on GitHub](https://github.com/ForsakenHarmony/audio-toolkit/issues/114)

### User outcome

Watch magnitude, phase and coherence change at one or more microphone positions while tuning a loudspeaker. Capture the responses before an adjustment and compare them with the live results. Use a live tuning layout in Measurement with the same project, plots and Inspector as sweeps. Reserve the separate Live mode for continuous monitoring.

### 3A. Measure with a mixer feed

Split the mixer signal before the system under test. Send one feed to the reference input and the other through the system to the loudspeaker. Connect the measurement microphone to a second input on the same interface. The recorded mixer feed sets time zero. Audio Toolkit opens only the input stream.

#### Set up and monitor

- Run multiple live measurements from one input stream on one interface and sample clock. Preserve frame alignment and show levels for each selected input. Support as many measurements as the available channels and processing capacity allow.
- Give each live measurement a project item with its own name, color, visibility, measurement input and reference delay. Allow multiple measurements to use the same channels.
- Enable [**Shared reference**](../GLOSSARY.md#audio-devices-and-channels) by default and show one reference selector. Turn it off to choose a reference for each measurement. Preserve individual assignments when toggling back and forth. Reference delay remains separate for each measurement.
- Set windowing, FFT size, averaging and any configurable transfer estimator once for all live measurements in the project. Each measurement accumulates its own observations using those settings.
- Save the live measurements, shared settings and routing with the project. Reopen with monitoring and playback stopped. Restore the selected channels when available and flag missing routes without silently substituting another device.
- Recompute changes to analysis settings from recent audio in the background. Use the available samples since the last reset and collect more only where needed. Changing the input device or channels starts a fresh history for the affected measurements.
- Open an input layout covering the channels configured for all live measurements, including stopped ones. Start and stop measurements individually or use **Start all** and **Stop all**. Keep the stream open until the last measurement stops. If a new route requires reopening the stream, make the interruption clear before applying it.
- Keep each stopped measurement's last valid response visible, marked as stopped and available to capture until it restarts, its configuration is replaced or the project closes.

#### Analyze the response

- Compute a continuous dual-channel transfer function. Default to frequency-dependent windows for live tuning and offer a fixed FFT size. Compare multiple FFTs with a separate window per frequency before choosing how to implement frequency-dependent analysis.
- Offer [live averaging](live-transfer-averaging.md) with Off, FIFO and low-pass filtering (LPF). Keep the history bounded and the result reproducible from the recording. Evaluate finite weighting against recursive filtering for responsiveness and replay accuracy.
- [Compare transfer function estimators and magnitude averages](live-transfer-averaging.md#compare-live-transfer-function-estimators-before-choosing-a-default) before choosing defaults or deciding which choices users can configure.
- Keep coherence available with response averaging off once enough observations exist. [Investigate a minimum history for coherence](live-transfer-averaging.md#estimate-coherence-with-response-averaging-off) that stays as close as possible to the audio behind the response.
- Show a continuously updated impulse response alongside magnitude, phase and coherence. Use a dedicated window for the impulse so users can inspect arrivals independently of the frequency resolution chosen for the live plot. Keep the impulse with the captured measurement.
- Leave gaps at frequencies with [weak excitation](../GLOSSARY.md#capturing-measurements). Continue measuring other frequencies. Distinguish missing data from low coherence.
- On complete reference loss, discard affected windows and reset averaging and coherence for measurements using that reference. Establish reference level and duration criteria using quiet signals and residual noise. Low coherence alone cannot establish reference loss. A stream gap affects all measurements on the stream. Resume with fresh contiguous audio. Provide **Reset averaging** during monitoring.
- Bound pending analysis work. If a worker falls too far behind, report the skipped sample interval and restart affected histories on contiguous audio. Keep acquisition, unaffected measurements and UI controls responsive. Skipping a repaint leaves analysis untouched.

#### Find and apply delay

- Use **Find delay** on live measurements, captures and sweeps wherever the recorded signals support it. Search the full usable band by default or isolate one octave around a chosen frequency, such as a subwoofer crossover. [Compare estimation methods](delay-finding.md#compare-delay-estimates-for-full-range-loudspeakers-and-subwoofers) to choose one default.
- Keep the original timing reference and report the [measured delay](../GLOSSARY.md#audio-devices-and-channels) before compensation. Offer Linear, Logarithmic and [Envelope Time Curve (ETC)](delay-finding.md#smaart-delay-finding-for-subwoofers) views of the same impulse response for live measurements, captures and sweeps.
- Show plausible arrivals on the impulse plot. When several fit, indicate the ambiguity and let the user choose. If the signal cannot support an estimate, explain why and leave the reference delay unchanged.
- **Apply** replaces the reference delay with the selected estimate. Keep it fixed until the user changes it. Allow manual entry in milliseconds or fractional samples and a reset to zero. Support at least −1 to +1 second when enough audio is available. Store signed delay in double-precision seconds and convert using the recording's sample rate.
- **Find all** estimates delays for running measurements. Review the estimates before applying them individually or together. Allow assigning one common reference delay to several measurements to preserve their relative timing.
- On the impulse plot, **Absolute** uses the original timing reference and **Relative** uses each measurement's compensated reference. A main at 12 ms and a subwoofer at 17 ms with 12 ms compensation appear at 0 and +5 ms in Relative. Switching axes leaves the analysis unchanged.

#### Capture and compare

- **Capture live** keeps the selected live measurement's latest completed result and settings, even if the display has yet to redraw. Retain the selected path's measured signal, reference and any generated stimulus used by that path. Exclude unrelated inputs. Add the capture to **Measurements** with a numbered suffix, such as **Front 1**.
- **Capture all** creates one independent project measurement per running live measurement, including hidden ones. Use a common sample position in the input stream and finish any remaining analysis asynchronously. Store each signal once in a [shared recording](adr/0007-save-projects-in-redb.md#project-contents). Each measurement has its own identity, reference, delay, analysis history and outcome.
- Each **Capture all** creates an ordinary, renameable project folder such as **Capture 1** or **Capture 2**. Keep the live names inside it, such as **Front**, **Middle** and **Rear**. Each measurement can move, change or export independently.
- Both actions reveal the new entries in the project tree and leave selection unchanged. Copy each live measurement's name, color and visibility at capture time. Later edits to either item affect only that item.
- Keep each accepted capture's audio, settings and membership stable while analysis finishes, even if live buffers turn over or a measurement stops. Deleting or restoring one capture preserves the shared recording for its siblings.
- If one measurement cannot produce a result, keep its available audio and explain why it failed. Preserve the other results and offer reanalysis where the samples permit it.
- Enable **Capture live** as soon as a valid response exists, even while the average is filling. Show that it is filling and keep the actual observation count and averaging state with the result.
- Retain the most recent 10 seconds of contiguous audio when available, or more if any result needs it. Include the measured and reference signals, channel roles, timing, reference delay, window and averaging settings. Identify exactly which samples contributed to each result so extra audio is available for reanalysis without changing the original result.
- Treat the capture like a sweep in the project. [Reopen the saved result](adr/0007-save-projects-in-redb.md#open-and-migrate) without a device or a new analysis. Reanalysis keeps the original measured signal and reference signal fixed. Allow independent changes to reference delay, FFT and averaging wherever the retained audio supports them. Preserve the samples and other measurements. Later changes to live settings leave captured measurements unchanged.
- Automatically overlay visible captures without removing existing traces. Distinguish captured and live traces by line style so they can share a color. Hidden traces stay hidden. Make the same phase plot available for sweeps and label their timing reference. Live averaging combines observations within one measurement. Averaging separate measurements produces a new result.
- Export sweeps and captured live measurements to FRD with reference delay compensation applied by default. Offer an uncompensated export without changing the measurement. Identify the original timing reference, reference delay and whether compensation was applied in the file header. Allow exports, overwrite confirmations and error handling while monitoring continues.

### 3B. Measure with generated pink noise

Once the input-only workflow passes, use one [signal generator](../GLOSSARY.md#capturing-measurements) to play continuous, full-range random pink noise. Send identical samples to every selected output on the same interface at the same sample position. This lets one output drive the loudspeaker and another supply a physical reference.

- Set the generator's long-term [RMS level](../GLOSSARY.md#levels-and-warnings) in dBFS. Display measured output RMS and sample peak. A full-scale sine reads −3.01 dBFS RMS. Sweeps keep their playback peak control.
- Target a fixed 12 dB crest factor. Offer −60 to −18 dBFS RMS with a new-project default of −24 dBFS RMS (nominal peak −12 dBFS). Maintain at least 6 dB of digital sample peak headroom, including during the one-second fade on each start and live gain changes. Verify the upper limit when comparing hard limiting, soft limiting and generation with controlled peaks.
- Change level smoothly during playback. Stop playback before changing outputs. Level adjustments leave averaging and coherence running while the reference remains usable. Keep the actual outgoing signal and level changes with the capture. **Reset averaging** lets the user isolate the response at a new level.
- Run the generator alone or alongside live measurements. **Start all** and **Stop all** affect only measurements. Starting or stopping the generator leaves input monitoring alone. Keep a generator stop action accessible with the controls hidden and a shortcut to silence the generator immediately. Closing the project stops both operations.
- One project owns audio across windows. Starting the other direction in that project preserves the first stream. Release ownership only after the last stream closes. A failed start must leave an existing operation running.
- Require the generator and live measurements to be stopped before a sweep. Preserve their configuration and captures. The sweep owns playback and recording until it finishes or is cancelled.
- Save the signal type, level and output routing in the project. Reopen with playback off. Flag missing outputs without substituting another channel. Reconnecting a device never resumes playback automatically.
- Offer [virtual loopback](adr/0005-separate-input-collection-from-playback.md#audio-workflows) in both shared and individual live reference selectors. Its outgoing samples set time zero and measured delay can include computer and interface latency. With electrical loopback, route an output back to a second input on the microphone interface. The recorded return sets time zero.
- Verify how each backend relates outgoing samples to the input timeline across independent starts, gaps and restarts. Retain the timing evidence needed to reproduce that relationship. If alignment cannot be established, explain why virtual analysis is unavailable and continue measurements with usable physical references.
- To compare timing references, configure two live measurements of the same microphone, one using virtual loopback and one using the electrical return. Run them simultaneously. Even a single electrical capture keeps the original generated stimulus alongside the two inputs, with timing and output routes. **Capture all** stores those same three signals once. Each measurement keeps the reference chosen at capture through offline reanalysis.
- Start monitoring with virtual loopback even when playback is off. Show microphone activity and an empty reference meter (−∞ dBFS) without a separate message. Wait for the user to start playback. Analysis starts automatically when enough usable reference audio arrives.

### Deferred

Defer adjustable noise frequency limits, configurable crest factor, periodic noise, other generator signals, independent generators and per-output processing. Revisit periodic excitation with fixed-duration noise measurements or RTA. Defer automatic delay tracking. Additional delay search controls and relative delay comparisons belong to [Milestone 5](#milestone-5-predict-and-verify-alignment). RTA, spectrograms and averages across simultaneous microphone positions can wait until Milestone 6. Test clock drift before supporting independent clocks.

### What the next milestone needs

Reuse input monitoring for a single calibration input and aligned recording for sweeps with an electrical timing reference. Keep channel roles with the analysis so the same input can serve as the measured signal during calibration or the reference during a measurement. Reuse the generator's synchronized output routing for multi-output sweeps.

### Automated checks

Use aligned fake inputs with known gain and delay. Verify impulse, magnitude, phase, coherence and relative delay against fixtures. Adding the same delay to both paths must leave the relative delay unchanged. Exercise reference loss, dropped frames and recovery.

Exercise signed fractional delays at multiple sample rates. Check a 17 ms arrival with 12 ms compensation. The residual is +5 ms and **Apply** sets 17 ms. Switch time axes and verify the underlying result stays unchanged. Test a stronger reflection, a band-limited subwoofer and a band without usable excitation. Check that ambiguous arrivals remain selectable and a failed search leaves compensation intact.

Export a pure 1 ms delay with 1 ms of compensation. At a synthetic 250 Hz point, expect 0° by default and −90° with compensation omitted. For sweeps and live captures of the same path, use each exported frequency `f` in Hz. Expect 0° compensated and `−0.36 × f` degrees uncompensated, wrapped to ±180°. Preserve the native grid and verify timing metadata. Switching between Linear, Logarithmic and ETC or changing the impulse time axis must leave each export unchanged.

Use the same deterministic signals for research, headless analysis and desktop checks. Run with frequent, delayed and suspended redraws. Compare results at identical sample positions. Advance analysis beyond the last redraw and verify that capture keeps the latest completed result with its matching audio and settings. Delay analysis and storage independently beyond buffer turnover. Change settings and stop a measurement. Verify that pending captures survive and the UI still handles input and Stop without waiting.

Configure three microphones, two sharing one reference and a third using a second feed. Toggle **Shared reference** on and off and verify the individual assignments return. Start the highest configured input last and check that the stream stays open. Change the shared FFT size and verify that all three update. Change one reference delay and compare that result with offline analysis of the same recent samples. Verify that the other delays stay fixed.

Use **Capture live** and check the recording contains only the selected pair. Delay one analysis worker and use **Capture all**. Verify that the three results use a common sample position, the recording contains five distinct channels and the shared reference appears once. Mute the second feed and repeat. Keep the first two results and the available audio for the third, with an explanation of the missing result.

Select **Front** and capture it twice without reselecting it. Check **Front 1** and **Front 2** appear under **Measurements**. Hide **Rear** and use **Capture all** twice. Verify the two numbered folders, original names, colors, hidden rear traces and distinct live and captured line styles. Check that earlier overlays and selection survive. Rename a folder, move one capture and change its color. Reopen and verify the other captures and live configurations are unchanged.

Stop one measurement and capture its last result while the others continue. Hide a running trace and use **Capture all**. Verify that both running measurements reopen with their original channel roles and settings and that the stopped one was excluded. Stop the last measurement and check that another project can use the input device. Reopen the original project with and without that device. Verify that routing preferences survive and neither monitoring nor playback starts automatically.

Remove excitation in one band and check that other bands keep updating. Change gain during a full reference mute. Verify that recovery excludes the previous gain. Repeat with a stream gap and a manual reset. Capture five observations into a 16-observation average and reproduce those five offline.

Capture with the impulse plot hidden. After the live buffers have advanced, reopen the project and inspect the impulse. Recompute the original result for each window and averaging mode. Change the reference delay and FFT size offline and verify that the recording is unchanged.

Play noise on outputs 1 and 3. Check sample equality and alignment, silence on output 2 and the exact virtual reference. Stop all measurements while playback continues, then restart them and silence the generator with its panel hidden. Check that inputs keep running. Try a sweep with each operation active separately and together. Reopen with an output missing and reconnect it. Verify that playback waits for an explicit start.

Start virtual loopback monitoring in silence. Check the reference meter before playback and the one-second fade on each start. Verify measured RMS and sample peak against outgoing samples at −60, −24 and −18 dBFS RMS. Check the −6 dBFS sample ceiling across starts, gain changes and restarts. Change the target during an average and capture across the transition. Reproduce the result offline. Repeat with a manual reset and confirm earlier observations are excluded. Verify that output routing can change only while playback is stopped.

Run virtual and electrical references on the same microphone. Capture the electrical measurement alone, then both together. Check for three unique signals in each recording and two independent measurements in the second capture. Reopen offline, adjust one reference delay and reanalyze it. Check both original reference assignments, the untouched sibling result and each export's timing metadata. Disconnect the electrical return and verify the virtual measurement continues.

### Manual hardware checks

Record the interface, backend, sample rate and physical connections for each run. Verify the mixer-feed workflow opens only inputs. Check the effect of disconnecting the interface and releasing it to another project.

For generated noise, drive the loudspeaker and electrical return from separate outputs on the same interface. Compare the same microphone against each timing reference. Repeat with playback and monitoring started in the opposite order. Record any change in measured delay and whether the backend can establish alignment. Check the generator stop shortcut with its panel hidden.

### Completion scenario

**3A.** On one interface, monitor a microphone and mixer feed without opening an output. Find and apply the delay, choose **Capture live**, change the system EQ and compare the live response with the saved trace. Mute and restore the reference and check recovery. Reopen the project and reproduce the captured result from its audio and settings.

Add a second microphone using the same reference. Set different reference delays, choose **Capture all** and verify that each position has its own measurement. Reanalyze one capture without changing the other.

**3B.** Use the pink-noise generator and **Capture all** to compare virtual and electrical loopback simultaneously on the same microphone. Stop playback and verify that input monitoring continues. Reopen both measurements and verify that each uses its original reference.

## Milestone 4: Calibrate and compare measurements

### User outcome

Compare two calibrated responses, inspect the effect of a reflection and share a chart.

### Planned work

- Import microphone calibration files and measure interface response and latency through loopback calibration.
- Calibrate absolute SPL against a known acoustic level for a specific microphone, input and gain setting. Keep input meters in dBFS when that calibration is unavailable.
- Reuse Milestone 3's aligned input collection for sweeps. With one input, keep the generated sweep as the timing reference. With an electrical loopback on a second input, use the return for timing and retain both channels and their roles.
- Measure the input noise floor during a quiet interval before playback and show its spectrum in input-level units, separate from the transfer magnitude.
- Add impulse windowing, fractional-octave smoothing, overlays and averages. Changing the impulse window updates the measurement. Zoom, phase wrapping and temporary smoothing affect only the view.
- Export charts as PNG or SVG.

Each [direct source](adr/0004-keep-direct-sources-of-derived-results.md) gets equal weight by default, even when it is itself an average. Changing one measurement's calibration updates every average that depends on it. Reject circular dependencies.

### Checks and completion scenario

Verify microphone and loopback calibration against known fixtures. Test that a common delay cancels when the electrical return sets time zero. Check the SPL reading against a known level.

On hardware, calibrate the setup, capture two sweeps with a loopback and save their average. Reopen the project and verify the reference and roles in the Inspector. Change calibration and check that the traces and their average update while the recordings stay intact. Change smoothing, inspect the exported chart outside Audio Toolkit and verify that the data export stays unchanged.

## Milestone 5: Predict and verify alignment

### User outcome

Predict how a main loudspeaker and subwoofer will sum, apply the settings on an external processor and check the prediction with a new measurement.

### Planned work

- Apply parametric EQ, shelves, high-pass and low-pass filters, gain, delay and polarity to measured responses.
- Inspect unwrapped phase and group delay. Simulate an active crossover, account for driver offsets and predict summation. Preserve the relative timing of the sources and require a common timing reference for summation.
- Extend the delay finder with independent lower and upper frequency limits, presets and a time range to isolate arrivals. Offer alternative estimation methods where testing shows a distinct benefit. Compare arrival times relative to a chosen measurement and preview how changing delay affects the sum at the crossover.
- Create a processing chain in the project tree. Edit its settings and sources in the Inspector. Two measurements that use the same EQ share its settings. Duplicate the chain to edit one independently.
- Support undo and redo for edits and explicit resampling when an operation requires it. Keep the original recordings intact.

### Completion scenario

Measure the main and sub separately at one microphone position using the same reference delay. Predict their combined response and compare it with a measurement of both playing together. Repeat after changing polarity. Hardware control and automatic fitting can follow later.

## Milestone 6: Monitor levels and multiple positions

### User outcome

Check how response and level vary across a listening area while the system runs.

### Possible work

- FFT spectrum analysis, RTA and spectrogram views
- averages across simultaneous microphone positions using the live measurements from Milestone 3
- calibrated SPL, peak, Leq and loudness metering
- A, C and Z weighting, Fast and Slow averaging, feedback and limit alerts

Compare two microphone positions against one reference. Keep each response available alongside their average. Verify level readings against a known source and indicate which inputs have valid SPL calibration. IEC 61672 Class 2 compliance needs its own validation plan.

## Milestone 7: Measure directivity

### User outcome

Compare on-axis and off-axis responses and predict how a crossover changes coverage.

### Possible work

- manual turntable measurements organized as angle sweeps
- quasi-anechoic extraction, frequency-dependent windowing and nearfield and farfield merging for low-frequency splicing
- polar, sonogram and directivity views
- Spinorama and CEA-2034 results
- import of common frequency-response, phase, impedance and text formats

Keep each measurement series together in the project tree. Suppose a sweep has seven angles. If you select the series for an average, adding an eighth angle updates it. If you select the seven measurements individually, the average keeps those seven inputs. Either way, edits to a selected measurement update the average.

Each operation determines how many outputs to produce and names them. A two-way crossover applied to three angles produces six results. The tree shows the same three angles under Low and High. Select a whole band or one result. Each result keeps its source angle.

## Milestone 8: Measure decay and distortion

### User outcome

Compare a loudspeaker at different playback levels and judge distortion against the measured noise floor.

### Possible work

- harmonic distortion, RT60, spectral decay and step response
- minimum-phase derivation and psychoacoustic smoothing
- alternative impulse-response stimuli and spectral reassignment where they improve resolution
- [Fast Subband Adaptive Filtering (FSAF) measurements](https://www.roomeqwizard.com/betahelp/help/html/fsafmeasurement.html) with noise or a selected passage of music

Verify harmonic distortion with sweeps first. For FSAF, start with playback and microphone capture on a shared clock. Record the noise floor before playback and keep a virtual loopback of the stimulus as the timing reference. Estimate the linear impulse response and let users listen to the residual, the difference between the microphone recording and the predicted linear response. Show total distortion plus noise (TD+N) alongside the measured noise floor.

Build a clean-room Rust implementation of FSAF from published theory and a specification of observable behavior. Keep the MATLAB and Java source code out of the implementation process. Generate independent test signals with a known delay and impulse response, then inject noise and distortion separately to check the residual.

## Milestone 9: Design and deploy DSP configurations

### User outcome

Turn a verified processing chain into a reusable system preset, apply it to a supported processor and measure each output.

### Possible work

- FIR, linear-phase and mixed-phase filters
- target curves and bounded automatic fitting
- limiters, compressors, routing and matrices
- hardware-neutral DSP parameter models and presets for loudspeakers and complete systems
- export to selected hardware DSPs and direct control integrations
- measurement-point sequencing and automated measurement of DSP output ways
- virtual-soundcheck reference comparison

## Later modules

These modules have no scheduled order. Move one into the roadmap when it becomes a priority.

- [Electrical measurement](ideas.md#electrical-measurement)
- [Acoustic measurement](ideas.md#acoustic-measurement)
- [Automation and integration](ideas.md#automation-and-integration)
- [Design modules](ideas.md#design-modules)
- [Venue planning](ideas.md#venue-planning)
