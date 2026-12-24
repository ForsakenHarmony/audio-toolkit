# Audio Toolkit roadmap

The first milestone lets a loudspeaker developer or system engineer measure one loudspeaker in a controlled setup. The second lets them calibrate, save and reopen the project.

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

## Milestone 2: Calibrate, save and reopen measurements

### User outcome

Calibrate, save and reopen a project, then export measurements with their original recordings and sample rates intact.

### Included work

- Create, save and reopen projects with their recordings, measurements, traces and source links. Keep the acquisition settings, metadata, warnings and analysis parameters needed to reproduce each measurement.
- Import microphone calibration files. Measure interface response and latency through loopback calibration. Editing calibration updates the measurement and leaves the recording intact.
- Use the generated sweep as the default timing reference for one input. Optionally record an electrical loopback on a second input alongside the microphone. In that case, use the return as the timing reference and keep both channels and their roles.
- Display phase alongside impulse and magnitude. Mark recordings that differ from the project sample rate.
- Allow frequency plots to compare recordings at different sample rates. Reject attempts to combine their sample buffers and name both recordings and rates in the error.
- Export frequency, magnitude, phase, units and measurement metadata in one text format. Zoom, phase wrapping and temporary smoothing affect only the view. Export charts as PNG or SVG.

### Deferred

- Editing processing chains
- Automatic or silent resampling
- Continuous analysis
- Undo and redo across every action
- Importing every third-party format
- ASIO and JACK support unless needed to complete native platform validation

### What the next milestone needs

Save source links and processing parameters so analysis can recompute a measurement from the original recording without UI state.

### Automated checks

- Round-trip projects without changing recordings, metadata, or relationships.
- Recompute fixed measurements after reopening a project.
- Verify microphone and loopback calibration against known fixtures.
- With a known delay common to both inputs, verify that timing relative to the loopback retains only the difference between the paths. Check that the selected reference survives saving and reopening.
- Change calibration and verify that the measurement updates while its recording stays unchanged. Change display settings and verify that the exported data stays unchanged.
- Detect sample-rate conflicts only for operations that require matching rates.
- Check data exports against documented fixtures.

### Manual hardware checks

- Create and apply a microphone calibration.
- Run a loopback calibration.
- Record a microphone and an electrical timing reference together. Verify the channel roles and timing reference in the Inspector.
- Capture, save, close, reopen, and inspect a project.
- Compare measurements from recordings with matching and differing sample rates.
- Export a trace and chart, then inspect both outside Audio Toolkit.

### Completion scenario

Calibrate the setup, capture a response and save the project. Quit the app and reopen the project. Check that the measurement still links to its recording and that the impulse, magnitude and phase traces recompute within the analysis test tolerances. Check for a sample rate mismatch marker without repeated labels on every trace. Export the response and a chart.

## Milestone 3: Refine measurements

### User outcome

Clean up and compare responses while keeping the original recordings.

### Planned work

- time windowing
- frequency-dependent windowing
- fractional-octave and psychoacoustic smoothing
- nearfield and farfield merging
- phase unwrapping and minimum-phase derivation
- group delay
- averaging, overlays, and comparison
- explicit resampling when an operation requires it
- import of common frequency-response, phase, impedance, and text formats
- undo and redo for editing operations

Changing the impulse window updates the measurement. Temporary smoothing changes only the plot. Combining measurements creates a separate result.

Each [direct source](adr/0004-keep-direct-sources-of-derived-results.md) gets equal weight by default, even when it is itself an average. Changing one measurement's calibration updates every average that depends on it. Reject circular dependencies.

## Milestone 4: Measure continuously

### User outcome

Check signal quality and timing while the system is running.

### Planned work

- FFT spectrum analysis
- RTA and spectrogram views
- continuous dual-channel transfer functions with a selectable reference signal from virtual loopback or a physical input, including electrical loopback
- **Capture live** to keep the current measurement, its analysis settings and the audio used to compute it, including any reference channel
- coherence
- delay finding across a configured frequency range, including subwoofer frequencies
- simultaneous multi-input capture
- multi-microphone averaging
- channel-role and routing controls
- level metering

Keep enough recent audio to reanalyze a captured result without saving the whole session. Live averaging combines successive observations within one measurement. Save that setting with the analysis. Averaging several measurements creates a separate result.

Extend the two-input timing workflow from Milestone 2 to continuous monitoring and multiple measurement inputs. Test dropouts when continuous acquisition begins. Test clock drift when streams have independent clocks.

## Milestone 5: Characterize loudspeakers

### User outcome

Measure how a loudspeaker behaves at different angles, levels and frequencies.

### Possible work

- distortion and harmonic analysis
- [Fast Subband Adaptive Filtering (FSAF) measurements](https://www.roomeqwizard.com/betahelp/help/html/fsafmeasurement.html) with noise or a selected passage of music
- RT60, spectral decay, and step response
- quasi-anechoic extraction and low-frequency splicing
- manual turntable measurements organized as angle sweeps
- polar, sonogram, and directivity views
- Spinorama and CEA-2034 results
- alternative impulse-response stimuli where they improve a workflow
- spectral reassignment where ordinary analysis cannot provide the required resolution

For FSAF, start with playback and microphone capture on a shared clock. Record the noise floor before playback and keep a virtual loopback of the stimulus as the timing reference. Estimate the linear impulse response and let users listen to the residual, the difference between the microphone recording and the predicted linear response. Show total distortion plus noise (TD+N) alongside the measured noise floor.

Build a clean-room Rust implementation of FSAF from published theory and a specification of observable behavior. Keep the MATLAB and Java source code out of the implementation process. Generate independent test signals with a known delay and impulse response, then inject noise and distortion separately to check the residual.

Keep each measurement series together in the project tree. Suppose a sweep has seven angles. If you select the series for an average, adding an eighth angle updates it. If you select the seven measurements individually, the average keeps those seven inputs. Either way, edits to a selected measurement update the average.

Split this milestone into smaller workflows before scheduling it.

## Milestone 6: Design systems

### User outcome

Use measured responses to design a DSP configuration and predict how it will change the sound before applying it.

### Possible work

- parametric EQ, shelves, high-pass, low-pass, gain, delay, and polarity
- FIR, linear-phase, and mixed-phase filters
- active crossover simulation
- driver offsets, alignment, and predicted summation
- target curves and bounded automatic fitting
- limiters, compressors, routing, and matrices
- presets for loudspeakers and complete systems
- hardware-neutral DSP parameter models
- export to selected hardware DSPs

Create a processing chain in the project tree. Edit its settings and sources in the Inspector. Two sweeps that use the same EQ share its settings. Duplicate the chain to edit one independently.

Each operation determines how many outputs to produce and names them. A two-way crossover applied to three angles produces six results. The tree shows the same three angles under Low and High. Select a whole band or one result. Each result keeps its source angle.

## Milestone 7: Deploy and monitor systems

### User outcome

Plan measurements, apply the design and monitor the installed system.

### Possible work

- venue and system layout
- speaker placement, angle, and splay
- coverage and interference maps
- reflection analysis
- microphone position estimation from delay
- measurement-point sequencing
- automated measurement of DSP output ways
- selected DSP control integrations
- virtual-soundcheck reference comparison
- SPL, peak, Leq, and loudness metering
- A, C, and Z weighting
- Fast and Slow averaging
- feedback and limit alerts

IEC 61672 Class 2 compliance needs its own validation plan. Weighting and averaging controls alone cannot establish compliance.

## Later modules

These modules have no scheduled order. Move one into the roadmap when it becomes a priority.

- [Electrical measurement](ideas.md#electrical-measurement)
- [Acoustic measurement](ideas.md#acoustic-measurement)
- [Automation and integration](ideas.md#automation-and-integration)
- [Design modules](ideas.md#design-modules)
