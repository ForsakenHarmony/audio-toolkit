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
- Choose inputs, generated output and reference signals independently for each [audio workflow](adr/0005-separate-input-collection-from-playback.md#audio-workflows).
- Only CPAL calls platform audio APIs. Check device formats, sample rates, channel layouts and buffer support before opening streams.
- Keep real-time callbacks independent of GPUI and UI state. Keep backend handles and stream types out of projects, recordings and measurements.
- Keep real-time buffers, generated samples and recordings in `f32`. Use [double precision for offline analysis and derived measurement data](adr/0006-use-double-precision-for-offline-analysis.md). Narrow results only where a rendering API requires `f32`.

### Recordings and sample rates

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

### User outcome

Watch magnitude, phase and coherence change while tuning a loudspeaker. Keep a measurement before making an adjustment and compare it with the live response.

### First workflow

Split the mixer signal before the system under test. Send one feed to the reference input and the other through the system to the loudspeaker. Connect the measurement microphone to a second input on the same interface. The recorded mixer feed sets time zero. Audio Toolkit opens only the input stream.

- Assign measurement and reference roles to two channels in one stream. Show both input levels and preserve frame alignment.
- Compute a continuous dual-channel transfer function with live averaging. Find delay over a chosen frequency range, including subwoofer frequencies. Show the measured delay and let the user adjust reference delay for analysis without changing the recording.
- If the reference disappears or the stream reports a gap, discard affected windows. Resume with contiguous audio and keep invalid windows out of the average.
- **Capture live** keeps the current result while monitoring continues. Retain both channels for every window used in the result, along with channel roles, timing, reference delay and averaging settings. Bound the averaging history so the saved audio can reproduce the result without storing the whole session.
- Overlay the captured response on the live trace. Make the same phase plot available for sweeps and label their timing reference. Live averaging combines observations within one measurement. Averaging separate measurements produces a new result.

### Automated checks

Use aligned fake inputs with known gain and delay. Verify magnitude, phase, coherence and relative delay against fixtures. Adding the same delay to both paths must leave the relative delay unchanged. Exercise reference loss, dropped frames and recovery. Recompute a saved capture after the live buffers have advanced.

### Completion scenario

On one interface, monitor a microphone and mixer feed without opening an output. Find the delay, choose **Capture live**, change the system EQ and compare the live response with the saved trace. Mute and restore the reference and check recovery. Reopen the project and reproduce the captured result from its audio and settings.

### Follow-up for systems without a mixer feed

Once the input-only workflow passes, add an independently controlled pink-noise generator. Offer [virtual loopback or a recorded electrical loopback](adr/0005-separate-input-collection-from-playback.md#audio-workflows). Keep the selected reference with the capture. With virtual loopback, measured delay can include computer and interface latency. Check that stopping playback leaves input monitoring running.

RTA, spectrograms and simultaneous measurements at multiple positions can wait until Milestone 6. Test clock drift before supporting independent clocks.

## Milestone 4: Calibrate and compare measurements

### User outcome

Compare two calibrated responses, inspect the effect of a reflection and share a chart.

### Planned work

- Import microphone calibration files and measure interface response and latency through loopback calibration.
- Calibrate absolute SPL against a known acoustic level for a specific microphone, input and gain setting. Keep input meters in dBFS when that calibration is unavailable.
- Reuse the two aligned inputs from Milestone 3 for sweeps. With one input, keep the generated sweep as the timing reference. With an electrical loopback on a second input, use the return for timing and retain both channels and their roles.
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
- Create a processing chain in the project tree. Edit its settings and sources in the Inspector. Two measurements that use the same EQ share its settings. Duplicate the chain to edit one independently.
- Support undo and redo for edits and explicit resampling when an operation requires it. Keep the original recordings intact.

### Completion scenario

Measure the main and sub separately at one microphone position using the same reference delay. Predict their combined response and compare it with a measurement of both playing together. Repeat after changing polarity. Hardware control and automatic fitting can follow later.

## Milestone 6: Monitor levels and multiple positions

### User outcome

Check how response and level vary across a listening area while the system runs.

### Possible work

- FFT spectrum analysis, RTA and spectrogram views
- simultaneous measurement inputs, channel routing and multi-microphone averaging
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
