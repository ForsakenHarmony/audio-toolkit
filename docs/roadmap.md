# Audio Toolkit roadmap

This is the internal product roadmap for Audio Toolkit. It orders work by user outcome and technical dependency. It does not assign dates.

The current milestone and the one after it should contain enough detail to plan engineering work. Later milestones describe capabilities and may change as earlier work teaches us more.

Unscheduled work belongs in the [idea pool](ideas.md).

## Product focus

The first user is a loudspeaker developer or system engineer measuring one loudspeaker in a controlled setup.

> In the Capture panel, select one input and one output channel on the same audio interface at the project sample rate. Choose **Capture sweep** to play a logarithmic sweep and record the response. Inspect the resulting measurement’s impulse and magnitude traces.

The [glossary](../GLOSSARY.md) distinguishes the Capture action from the recording it preserves. Stimulus and duration are independent choices. For example, pink noise can be used for a fixed duration or continuously. Milestone 1 exposes only a single sweep.

Users can organize related items in project folders regardless of type. Moving an item between folders leaves its inputs and any results that depend on it unchanged.

Each measurement can carry its own horizontal and vertical angles, distance, position name and loudspeaker or driver identity. Those details survive renaming and moving items.

## Planning rules

Each milestone must state:

- the user outcome
- included work
- explicitly deferred work
- architecture needed by the next milestone
- automated checks
- manual hardware checks
- a completion scenario

A milestone is complete when its completion scenario works, not when every planned ticket has landed.

## Engineering constraints

These constraints apply to all milestones.

- Audio acquisition and analysis must run without GPUI. UI code calls a library API and does not own audio processing.
- The same acquisition coordinator must work with CPAL and deterministic fake audio transports.
- CPAL is the operating-system audio boundary. Application code must not call CoreAudio, WASAPI, or ALSA APIs directly.
- Acquisition is capability-driven. The application checks device formats, sample rates, channel layouts, and buffer support instead of assuming backend behavior.
- The project sample rate is configurable and applies to new acquisitions. A device must support it before the application can use that device for acquisition.
- Each recording stores its actual sample rate. Changing the project sample rate does not reinterpret existing recordings.
- The UI shows the project sample rate by default. It marks recordings that use a different rate.
- The application must never resample silently. Operations that require matching rates must reject incompatible inputs until explicit, non-destructive resampling exists.
- CPAL sample formats are converted to `f32` at the audio boundary. All sample buffers and DSP inputs and outputs use `f32`. An algorithm may use `f64` intermediate scalar values, but it must not expose a second sample-buffer type.
- Recordings contain identified input channels even while the first UI exposes one. Channel roles and measurement paths must be explicit.
- Recordings are immutable. Each measurement retains its sources, which may include other measurements. A [completed recording survives analysis failure](adr/0003-retain-recordings-independently-of-analysis.md).
- Each recording stores its sample counts and any stream timestamps supplied by the backend. DSP must read these values and the sample rate from the recording.
- Real-time audio callbacks must not depend on GPUI or mutate UI state.
- Backend-specific handles and stream types must not appear in projects, recordings, or measurements.
- Build only what the current milestone needs. Each ticket must name any next-milestone requirement that constrains its design.

## Milestone 1: Capture a response

### User outcome

A user can capture an uncalibrated relative response from one loudspeaker, view its impulse and magnitude traces, and see clipping or stream failures.

### Included work

- Start Measurement with an empty, unsaved project. Keep the [simulated workspace in the separate demo](adr/0001-share-desktop-components-with-the-demo.md).
- Put device and channel selection, project sample rate, stimulus settings, level meters and **Capture sweep** together in a dedicated Capture panel.
- Enumerate audio hosts and devices through CPAL.
- Target CPAL's CoreAudio, WASAPI, and ALSA backends without calling their platform APIs directly. Verify support for each backend separately.
- Use **Audio device** for a shared selection or **Input device** and **Output device** for separate selections. Select one input channel and one output channel on the same physical audio interface.
- Require both input and output to support the configured project sample rate.
- Generate and play a logarithmic sweep.
- Record the input for the full acquisition.
- While a sweep is running, show progress and **Stop** even when the Capture panel is hidden. Support this from the first hardware sweep. Stopping during playback ends playback and recording without adding an incomplete recording to the project.
- Preserve the stimulus, samples, device identity, channel selection, sample counts, available stream timestamps, sample rate, and stream configuration in the recording.
- Detect clipping and stream failures.
- Analyze the recording against the generated sweep to produce one measurement with impulse and magnitude traces. Label impulse timing as uncalibrated. The measured delay can include computer and audio interface latency.
- Show one project tree item per completed sweep. The measurement's Inspector exposes the recording, metadata and warnings. If analysis unexpectedly fails, the same item shows the recording and offers **Retry analysis** without replaying the sweep.
- Show the generated playback level and recorded input level during acquisition using the [shared audio controls and units](adr/0002-separate-audio-units-from-display-scales.md).
- Display the impulse trace, magnitude trace, acquisition metadata, and clipping or stream-failure warnings.
- Keep each completed recording in memory until the project closes, even if analysis fails.
- Keep acquisition and analysis independent of GPUI.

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

### Enables next

The domain model must support persistent projects, calibration metadata, and additional traces without changing existing recordings. Saved project files must identify their format version so older files can be migrated.

### Automated checks

- Compile the application and run tests on macOS, Windows, and Linux from the first headless workflow onward.
- Test sweep generation with known parameters.
- Recover known gain, delay, and impulse responses through a deterministic fake transport.
- Verify that changing the recording lead-in leaves the recovered delay relative to the generated sweep unchanged.
- Test clipping, levels, cancellation and stream failures with fake audio before enabling hardware playback.
- Hide the Capture panel during a fake sweep and verify that progress remains visible and **Stop** still cancels the sweep.
- Force an analysis error after recording completes. Verify that retrying uses the original samples, preserves warnings and produces traces on the same tree item without opening audio streams again.
- Produce repeatable impulse and magnitude results from fixed samples.
- Exercise the acquisition coordinator without GPUI or audio hardware.

### Manual hardware checks

On CoreAudio, WASAPI, and ALSA:

1. Identify the input and output channels of one audio interface.
2. Select a supported project sample rate.
3. Start a sweep, hide the Capture panel and confirm that **Stop** ends playback and recording. Then run a complete sweep.
4. Confirm that level and clipping feedback responds to the signal.
5. For a direct loopback test, route the interface output back to the selected input in place of the microphone. Confirm a dominant impulse and a magnitude response within the tolerance documented for the test interface and sample rate.
6. Disconnect or invalidate the stream and confirm that the application reports the failure.

A native backend counts as supported only after its automated and manual checks pass. Record the interface, sample rate, tolerance and outcome separately for each backend.

### Completion scenario

On at least one verified native backend, a user selects one output channel and one input channel on the same audio interface. They run a logarithmic sweep and see the resulting impulse and magnitude traces. The application shows the configuration used and reports clipping or stream failure. The headless workflow passes against deterministic fake audio in CI on macOS, Windows and Linux. Track the remaining manual backend checks independently so project work can continue.

## Milestone 2: Keep trustworthy projects

### User outcome

A user can calibrate, save, reopen, inspect, and export measurements while retaining their source recordings and actual sample rates.

### Included work

- Create, save, and reopen projects.
- Persist recordings, measurements, traces, acquisition settings, and their relationships.
- Import microphone calibration files.
- Measure interface response and latency through loopback calibration.
- Allow an optional electrical loopback on a second input alongside the microphone. Use the recorded return as the timing reference and retain both channels and their roles. Keep the generated sweep as the default reference for single-input measurements.
- Apply calibration as an editable analysis setting on the measurement. Changing calibration updates the measurement and preserves the original recording.
- Display phase alongside impulse and magnitude.
- Show the project sample rate and mark recordings that differ from it.
- Plot frequency-domain traces from recordings with different sample rates when the comparison does not combine their sample buffers.
- Reject any operation that combines sample buffers at different rates. The error must name the conflicting recordings and rates.
- Define and export one text format containing frequency, magnitude, phase, units, and measurement metadata.
- Export measurement data independently of display settings. Temporary smoothing, phase wrapping and zoom affect the view only.
- Export charts as PNG or SVG.
- Persist the acquisition metadata and warnings listed in Milestone 1, along with every analysis parameter needed to recompute a measurement.

### Deferred

- Editing processing chains
- Automatic or silent resampling
- Continuous analysis
- Undo and redo across every action
- Importing every third-party format
- ASIO and JACK support unless needed to complete native platform validation

### Enables next

Project persistence must represent immutable source recordings, source relationships, and processing parameters. Analysis code must recompute a measurement from its source recording and parameters without UI state.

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

A user calibrates a setup, captures a response, saves the project, closes the application, and reopens it. The measurement remains linked to its original recording and its impulse, magnitude, and phase traces. Recomputing them from their stored parameters passes the tolerances defined by the analysis tests. A differing sample rate is visible without adding labels to every trace. The user exports the response and a chart.

## Milestone 3: Refine measurements

### User outcome

A user can clean up and compare captured responses without overwriting source data.

Planned capabilities include:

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

Analysis settings such as the impulse window belong to the measurement. Combining measurements creates a separate result. Changing a view's smoothing leaves the analysis and any downstream results unchanged.

An average gives equal weight to each [direct source](adr/0004-keep-direct-sources-of-derived-results.md) by default. A source may itself be an average. Changing the calibration of one measurement updates any averages that depend on it, including nested averages. Reject relationships that would create a cycle.

## Milestone 4: Measure continuously

### User outcome

A user can inspect a system while it is running and judge the quality and timing of live measurements.

Planned capabilities include:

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

Keep a bounded history during live monitoring so users can reanalyze a captured result without retaining the entire session.

Live averaging combines successive observations within one measurement. Preserve its settings with the analysis. Averaging several selected measurements is a separate operation.

This extends the two-input timing workflow from Milestone 2 to continuous monitoring and multiple measurement inputs. Add clock-drift tests if one acquisition uses independently clocked streams. Add dropout tests when continuous acquisition begins.

## Milestone 5: Characterize loudspeakers

### User outcome

A loudspeaker developer can build a set of acoustic measurements that describes a loudspeaker beyond one response trace.

Possible capabilities include:

- distortion and harmonic analysis
- RT60, spectral decay, and step response
- quasi-anechoic extraction and low-frequency splicing
- manual turntable measurements organized as angle sweeps
- polar, sonogram, and directivity views
- Spinorama and CEA-2034 results
- alternative impulse-response stimuli where they improve a workflow
- spectral reassignment where ordinary analysis cannot provide the required resolution

The project tree keeps each measurement series together. Selecting the series as a source includes new members automatically. Selecting individual measurements keeps the selection fixed while changes to those measurements still update dependent results. For example, adding an eighth angle updates an average of the whole sweep and leaves an average of the seven individually selected angles unchanged.

The milestone will be split into smaller workflows when it approaches active planning.

## Milestone 6: Design systems

### User outcome

A user can design a DSP-based loudspeaker or system configuration on top of measured responses and predict the result before applying it.

Possible capabilities include:

- parametric EQ, shelves, high-pass, low-pass, gain, delay, and polarity
- FIR, linear-phase, and mixed-phase filters
- active crossover simulation
- driver offsets, alignment, and predicted summation
- target curves and bounded automatic fitting
- limiters, compressors, routing, and matrices
- presets for loudspeakers and complete systems
- hardware-neutral DSP parameter models
- export to selected hardware DSPs

Create a processing chain directly in the project tree and edit its settings and sources in the Inspector. Adding a second sweep to an EQ shares the same settings across both sweeps. Duplicating the chain gives the copy independent settings.

Each operation determines how many results it produces and names its outputs. Applying an operation to each member of a series preserves the association between each result and its source. For example, a two-way crossover applied to three angles produces six results. The tree groups them under Low and High, each with the same three angles. Users can select either band or an individual result.

## Milestone 7: Deploy and monitor systems

### User outcome

A system engineer can plan measurements, apply a design, and monitor the deployed system.

Possible capabilities include:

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

Any claim of IEC 61672 Class 2 compliance needs its own validation plan and should not be inferred from the presence of weighting and averaging controls.

## Later modules

These modules are not ordered. Promote one into the sequenced roadmap only when it becomes a product priority.

- [Electrical measurement](ideas.md#electrical-measurement)
- [Acoustic measurement](ideas.md#acoustic-measurement)
- [Automation and integration](ideas.md#automation-and-integration)
- [Design modules](ideas.md#design-modules)
