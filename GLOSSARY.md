# Audio Toolkit

Audio Toolkit helps loudspeaker developers and system engineers capture, analyze and compare acoustic and electrical measurements.

## Capturing measurements

**Capture**:
Keep a **Measurement** in a **Project**. **Capture sweep** and **Capture noise** start a one-time measurement, while **Capture live** keeps the current result of a **Live measurement**.
_Avoid_: Start acquisition, capture trace, take snapshot

**Stimulus**:
The signal that drives the system under test, such as a logarithmic sweep or pink noise. Pink noise can run for a fixed time or continuously.
_Avoid_: Measurement mode

**Signal generator**:
An independently controlled source of a **Stimulus**. It can send the same signal to several outputs while **Live measurements** start and stop independently.
_Avoid_: Live measurement

**Live measurement**:
A **Measurement** that updates as audio arrives. **Capture live** keeps the selected measurement and its source signals. **Capture all** creates one independent **Measurement** per running live measurement at the same sample position. They can share a **Recording** and a **Project folder**. Each keeps its own **Reference signal**.
_Avoid_: Noise measurement

**Analysis window**:
The span of audio used for one observation of a signal. Successive windows can overlap.
_Avoid_: Averaging time, impulse window

**Live averaging**:
An **Analysis** setting that combines successive observations within one **Live measurement**.
_Avoid_: Average of measurements

**Coherence**:
How consistently the measured signal relates to the **Reference signal** at a given frequency across observations. Low coherence alone does not identify the cause.
_Avoid_: Accuracy, confidence score

**Weak excitation**:
Too little energy in the **Reference signal** at a frequency to estimate the **Response** reliably there.
_Avoid_: Low coherence

**Recording**:
The original samples from one or more channels, along with their sample rate, channel identities, timing and **Stimulus** details. The samples and metadata never change.
_Avoid_: Capture, raw measurement

**Acquisition**:
The engineering term for collecting samples and coordinating playback. Once acquisition finishes, the **Recording** remains available even if **Analysis** fails.
_Avoid_: Start acquisition in the UI

## Audio devices and channels

**Audio device**:
An audio input or output you can select, or a device that provides both. A device can be virtual, and one **Audio interface** can appear as separate input and output devices.
_Avoid_: Endpoint

**Audio interface**:
The hardware that carries audio into or out of a computer.
_Avoid_: Audio device when referring specifically to hardware

**Channel**:
One input or output signal on an **Audio device**.
_Avoid_: Measurement path

**Channel role**:
The job a **Channel** has in an **Analysis**. The measurement channel supplies the measured response. The reference channel carries the **Reference signal**. The same recorded input can have different roles in different analyses.
_Avoid_: Channel number

**Measurement path**:
The route from one excitation output through the system under test to one recorded input.
_Avoid_: Channel

**Reference signal**:
The signal used for comparison when measuring a system's **Response** or delay.
_Avoid_: Reference channel for the signal itself

**Shared reference**:
A **Reference signal** used by several **Live measurements**. Each measurement can have its own **Reference delay**.
_Avoid_: Shared delay

**Timing reference**:
The event or signal that sets time zero for a **Measurement**. Playback and recording add delay, so the generated sweep and a recorded **Electrical loopback** can give different times for the same impulse peak.
_Avoid_: Latency calibration

**Measured delay**:
The estimated arrival time of the measured signal relative to the **Timing reference**, before compensation. Different frequency bands can give different estimates for the same **Measurement path**.
_Avoid_: Propagation time, reference delay

**Reference delay**:
The delay applied to the **Reference signal** during **Analysis** to compensate for a timing difference. It leaves the **Recording** unchanged.
_Avoid_: Measured delay, latency calibration

**Residual delay**:
The **Measured delay** minus the **Reference delay**. A positive value means the measured signal arrives later than the compensated reference, a negative value earlier.
_Avoid_: Offset

**Virtual loopback**:
A copy of Audio Toolkit's outgoing signal that acts as a **Reference signal** before the audio reaches the **Audio device**.
_Avoid_: System audio capture

**Electrical loopback**:
A physical connection from an **Audio interface** output back to an input. You can measure the return alone or record it alongside the microphone as a **Reference signal**.
_Avoid_: Virtual loopback

## Levels and warnings

**Sample peak**:
The largest absolute sample value on a **Channel** over a given interval. Audio Toolkit displays it in dBFS.
_Avoid_: True peak

**RMS level**:
The root mean square of the sample values over a given interval. Audio Toolkit uses the same **Full scale** reference for RMS and **Sample peak**. A sine wave peaking at 0 dBFS has an RMS level of −3.01 dBFS.
_Avoid_: Sample peak

**Crest factor**:
The ratio of **Sample peak** to root mean square over the same interval. In decibels it is the difference between those levels when both use the same reference.
_Avoid_: Headroom

**Full scale**:
The digital reference level of 0 dBFS. An integer input reaches full scale at either endpoint of its range, and a normalized floating-point input can reach or exceed it.
_Avoid_: Clipping

**Clipping**:
Distortion that occurs when a signal exceeds a limit and its peaks are cut off. A sample at **Full scale** can indicate clipping, but a single sample at that level does not prove it.
_Avoid_: Full scale

## Sources and results

**Source**:
An input to an operation. The inputs to an **Average** can include both individual **Measurements** and other averages.
_Avoid_: Original data

**Result**:
An output of an operation, such as the low band of a two-way crossover. A result can be a **Source** for another operation.
_Avoid_: Response for every kind of output

**Response**:
How a system reacts to a **Stimulus**, whether measured or predicted.
_Avoid_: Result when referring specifically to the system's behavior

**Trace**:
One plottable representation of a **Result**, such as the magnitude or phase of a **Response**.
_Avoid_: Graph, measurement

**Average**:
A **Result** that gives each selected **Source** equal weight by default. An average of eight measurements counts as one source when you combine it with another average.
_Avoid_: Live averaging

**Processing chain**:
A reusable sequence of operations, such as EQ followed by delay. All **Sources** that use the chain share its settings.
_Avoid_: Analysis settings

## Measurement

**Analysis**:
How Audio Toolkit interprets the source data for a **Measurement**. Settings include microphone **Calibration**, reference delay and the impulse window.
_Avoid_: Acquisition, display settings

**Calibration**:
A correction for the known response or latency of the measurement equipment. It changes the **Analysis** and leaves the **Recording** intact.
_Avoid_: EQ

**Measurement**:
A **Result** describing a system. It keeps links to its **Sources**, which can include a **Recording**, imported data, simulation parameters or other measurements.
_Avoid_: Recording, trace

**Measurement position**:
Where you took a **Measurement** relative to the system under test. A name, horizontal and vertical angles or a distance can describe the position.
_Avoid_: Folder name

**Measurement series**:
An ordered set of related **Measurements** across positions, angles or playback levels. Selecting the series as a **Source** includes later additions.
_Avoid_: Project folder, fixed selection

**Angle sweep**:
A **Measurement series** taken at different angles relative to the same loudspeaker or driver.
_Avoid_: Frequency sweep

**Display settings**:
Choices such as zoom, phase wrapping or temporary smoothing that change how a view draws its **Traces**. The underlying values stay the same.
_Avoid_: Analysis settings

**Single-path measurement**:
A **Measurement** of one **Measurement path**, from one output to one input.
_Avoid_: Single-channel measurement

## Projects

**Project**:
A collection of **Recordings**, **Measurements**, **Traces**, settings and related work. You can start a project before saving it and work on it across multiple sessions.
_Avoid_: Session

**Project folder**:
A way to organize related items in a **Project**. Moving an item between folders leaves its **Sources** and dependencies unchanged.
_Avoid_: Processing group

**Duplicate**:
Make an independently editable copy of a derived **Result**. The copy still follows the same **Sources**.
_Avoid_: Freeze

**Freeze**:
Keep a **Result** at its current values along with a record of how you produced it. Later changes to its **Sources** leave those values unchanged.
_Avoid_: Duplicate

**Project sample rate**:
The sample rate required for new **Recordings** in a **Project**. Changing it leaves existing recordings at their original rates.
_Avoid_: Global sample rate
