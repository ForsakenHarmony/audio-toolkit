# Audio Toolkit roadmap

This is the internal product roadmap for Audio Toolkit. It orders work by user outcome and technical dependency. It does not assign dates.

The current milestone and the one after it should contain enough detail to plan engineering work. Later milestones describe capabilities and may change as earlier work teaches us more.

Unscheduled work belongs in the [idea pool](ideas.md).

## Product focus

The first user is a loudspeaker developer or system engineer measuring one loudspeaker in a controlled setup.

The first complete workflow is:

> Select one input and one output channel on a duplex device that supports the project's sample rate, play a logarithmic sweep, record the response, and inspect its impulse and magnitude traces.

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
- Each capture stores its actual sample rate. Changing the project sample rate does not reinterpret existing captures.
- The UI shows the project sample rate by default. It marks a capture when that capture uses a different rate.
- The application must never resample silently. Operations that require matching rates must reject incompatible inputs until explicit, non-destructive resampling exists.
- CPAL sample formats are converted to `f32` at the audio boundary. All sample buffers and DSP inputs and outputs use `f32`. An algorithm may use `f64` intermediate scalar values, but it must not expose a second sample-buffer type.
- Captures contain identified input channels even while the first UI exposes one. Channel roles and measurement paths must be explicit.
- Captures are immutable. Analysis and later processing produce measurements that retain their relationship to the source capture.
- Each capture stores its sample rate, sample counts, and any stream timestamps supplied by the backend. DSP must not read this information from application-global state.
- Real-time audio callbacks must not depend on GPUI or mutate UI state.
- Backend-specific handles and stream types must not appear in projects, captures, or measurements.
- Build only what the current milestone needs. Each ticket must name any next-milestone requirement that constrains its design.

## Milestone 1: Capture a response

### User outcome

A user can acquire an uncalibrated relative response from one loudspeaker, view its impulse and magnitude traces, and see clipping or stream failures.

### Included work

- Enumerate audio hosts and devices through CPAL.
- Support CPAL's CoreAudio, WASAPI, and ALSA backends without calling their platform APIs directly.
- Select one output channel and one input channel on the same duplex device.
- Configure a project sample rate and reject devices that cannot use it for both sides of the acquisition.
- Generate and play a logarithmic sweep.
- Record the input for the full acquisition.
- Preserve the stimulus, samples, device identity, channel selection, sample counts, available stream timestamps, sample rate, and stream configuration in the capture.
- Detect clipping and stream failures.
- Derive an impulse response and magnitude response.
- Show the generated playback level and recorded input level during acquisition.
- Display the impulse trace, magnitude trace, acquisition metadata, and clipping or stream-failure warnings.
- Keep the capture in memory until the project or application closes.
- Keep acquisition and analysis independent of GPUI.

### Deferred

- Saving and reopening projects
- Microphone and interface calibration
- Absolute SPL
- Phase and group delay
- Processing and derived measurements
- Simultaneous multi-input capture
- Multiple physical audio devices in one acquisition
- ASIO and JACK
- Resampling
- Clock drift and dropout simulation

### Enables next

The domain model must support persistent projects, calibration metadata, and additional traces without changing existing captures. Saved project files must identify their format version so older files can be migrated.

### Automated checks

- Compile the application and run tests on macOS, Windows, and Linux.
- Test sweep generation with known parameters.
- Recover known gain, delay, and impulse responses through a deterministic fake transport.
- Detect clipping through fake input.
- Produce repeatable impulse and magnitude results from fixed samples.
- Exercise the acquisition coordinator without GPUI or audio hardware.

### Manual hardware checks

On CoreAudio, WASAPI, and ALSA:

1. Enumerate a duplex device and its channels.
2. Select a supported project sample rate.
3. Play and record a sweep.
4. Confirm that level and clipping feedback responds to the signal.
5. With a direct loopback connection, confirm a dominant impulse and a magnitude response within the tolerance documented for the test interface and sample rate.
6. Disconnect or invalidate the stream and confirm that the application reports the failure.

A native backend counts as supported only after its automated and manual checks pass.

### Completion scenario

On each supported operating system, a user selects a compatible duplex device, one output channel, and one input channel. They run a logarithmic sweep and see the resulting impulse and magnitude traces. The application shows the configuration used and reports clipping or stream failure. The same workflow passes against deterministic fake audio without opening a GPUI window.

## Milestone 2: Keep trustworthy projects

### User outcome

A user can calibrate, save, reopen, inspect, and export measurements while retaining their source captures and actual sample rates.

### Included work

- Create, save, and reopen projects.
- Persist captures, measurements, traces, acquisition settings, and their relationships.
- Import microphone calibration files.
- Measure interface response and latency through loopback calibration.
- Apply calibration without changing source captures.
- Display phase alongside impulse and magnitude.
- Show the project sample rate and mark captures that differ from it.
- Plot frequency-domain traces from captures with different sample rates when the comparison does not combine their sample buffers.
- Reject any operation that combines sample buffers at different rates. The error must name the conflicting captures and rates.
- Define and export one text format containing frequency, magnitude, phase, units, and measurement metadata.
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

Project persistence must represent immutable source captures, source relationships, and processing parameters. Analysis code must recompute a measurement from its source capture and parameters without UI state.

### Automated checks

- Round-trip projects without changing captures, metadata, or relationships.
- Recompute fixed measurements after reopening a project.
- Verify microphone and loopback calibration against known fixtures.
- Detect sample-rate conflicts only for operations that require matching rates.
- Check data exports against documented fixtures.

### Manual hardware checks

- Create and apply a microphone calibration.
- Run a loopback calibration.
- Capture, save, close, reopen, and inspect a project.
- Compare captures with matching and differing sample rates.
- Export a trace and chart, then inspect both outside Audio Toolkit.

### Completion scenario

A user calibrates a setup, captures a response, saves the project, closes the application, and reopens it. The original capture and its impulse, magnitude, and phase traces remain linked. Recomputing them from their stored parameters passes the tolerances defined by the analysis tests. A differing sample rate is visible without adding labels to every trace. The user exports the response and a chart.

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

Every processing operation creates a derived measurement linked to its source. The project never replaces the original capture.

## Milestone 4: Measure continuously

### User outcome

A user can inspect a system while it is running and judge the quality and timing of live measurements.

Planned capabilities include:

- FFT spectrum analysis
- RTA and spectrogram views
- continuous dual-channel transfer functions
- coherence
- delay finding across a configured frequency range, including subwoofer frequencies
- simultaneous multi-input capture
- multi-microphone averaging
- channel-role and routing controls
- level metering

This milestone introduces the first real multichannel requirements. Add clock-drift tests if one acquisition uses independently clocked streams. Add dropout tests when continuous acquisition begins.

## Milestone 5: Characterize loudspeakers

### User outcome

A loudspeaker developer can build a set of acoustic measurements that describes a loudspeaker beyond one response trace.

Possible capabilities include:

- distortion and harmonic analysis
- RT60, spectral decay, and step response
- quasi-anechoic extraction and low-frequency splicing
- manual turntable measurement sequences
- polar, sonogram, and directivity views
- Spinorama and CEA-2034 results
- alternative impulse-response stimuli where they improve a workflow
- spectral reassignment where ordinary analysis cannot provide the required resolution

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
