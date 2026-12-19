# Audio Toolkit

Audio Toolkit helps loudspeaker developers and system engineers capture, analyze and compare acoustic and electrical measurements.

## Capturing measurements

**Capture**:
The action of obtaining and keeping a **Measurement** in a **Project**. **Capture sweep** and **Capture noise** start a one-time **Measurement**, while **Capture live** keeps the current result of a **Live measurement**.
_Avoid_: Start acquisition, capture trace, take snapshot

**Stimulus**:
The signal that excites the system under test, such as a logarithmic sweep or pink noise. The same **Stimulus** can be used once or continuously.
_Avoid_: Measurement mode

**Live measurement**:
A **Measurement** that updates continuously as new audio arrives. Capturing it keeps a result for comparison while monitoring continues.
_Avoid_: Noise measurement

**Live averaging**:
An **Analysis** setting that combines successive observations within one **Live measurement**.
_Avoid_: Average of measurements

**Recording**:
The immutable audio samples from one or more channels, together with the sample rate, channel identities, timing and **Stimulus** information needed to interpret them.
_Avoid_: Capture, raw measurement

**Acquisition**:
The engineering term for collecting audio samples, including any coordinated playback. A successful **Acquisition** produces a **Recording** even if subsequent **Analysis** fails.
_Avoid_: Acquisition as a user-facing action

## Audio devices and channels

**Audio device**:
A selectable source of audio input, destination for audio output, or both. An **Audio device** may be virtual, and one **Audio interface** may appear as separate input and output devices.
_Avoid_: Endpoint

**Audio interface**:
Physical hardware that connects audio signals to a computer.
_Avoid_: Audio device when specifically referring to the hardware

**Channel**:
An individual input or output signal of an **Audio device**.
_Avoid_: Measurement path

**Channel role**:
The purpose of a **Channel** in a **Measurement**, such as excitation, measurement input or reference input.
_Avoid_: Channel number

**Measurement path**:
The relationship between an excitation output and a recorded input through the system under test.
_Avoid_: Channel

**Reference signal**:
The signal against which a measured signal is compared to determine the system's **Response** or delay.
_Avoid_: Reference channel when discussing the signal itself

**Timing reference**:
The event or signal that defines time zero for a **Measurement**. A generated sweep and a simultaneously recorded **Electrical loopback** can give different time origins because playback and recording add delay.
_Avoid_: Latency calibration

**Virtual loopback**:
An internal copy of Audio Toolkit's outgoing signal, available as a **Reference signal** before it reaches the **Audio device**.
_Avoid_: System audio capture

**Electrical loopback**:
A connection from a physical output of an **Audio interface** back to a physical input. The returned signal can be measured on its own or recorded alongside a microphone as a **Reference signal**.
_Avoid_: Virtual loopback

## Sources and results

**Source**:
An input to an operation. A **Measurement** or an **Average** can be a **Source** for another **Average**.
_Avoid_: Original data

**Result**:
An output of an operation, such as the low or high band of a two-way crossover. The same **Result** can serve as a **Source** for another operation.
_Avoid_: Response as a catch-all

**Response**:
How a system reacts to a **Stimulus**, whether measured or predicted.
_Avoid_: Result as a synonym for response

**Trace**:
One plottable representation of a **Result**, such as the magnitude or phase of a **Response**.
_Avoid_: Graph, measurement

**Average**:
A **Result** combining multiple selected **Sources**, each with equal weight by default. Another **Average** counts as one **Source** regardless of how many inputs it combines.
_Avoid_: Live averaging

**Processing chain**:
A reusable sequence of transformations, such as EQ and delay, applied to one or more **Sources**. Its settings belong to the chain and are shared across its **Results**.
_Avoid_: Analysis settings

## Measurement

**Analysis**:
The interpretation of source data to establish what was measured. **Analysis** settings include microphone **Calibration**, reference delay and the impulse window.
_Avoid_: Acquisition, display settings

**Calibration**:
A correction for the known response or latency of the measurement equipment. It is part of the **Analysis** and leaves the **Recording** intact.
_Avoid_: EQ

**Measurement**:
A **Result** describing a system, linked to its **Sources**. These can include a **Recording**, imported data, simulation parameters or other **Measurements**.
_Avoid_: Recording, trace

**Measurement position**:
The location of a **Measurement** relative to the system under test, described by a name, horizontal and vertical angles or distance.
_Avoid_: Folder name

**Measurement series**:
An ordered collection of related **Measurements**, for example across positions, angles or playback levels. As a **Source**, the series includes measurements added to it later.
_Avoid_: Project folder, fixed selection

**Angle sweep**:
A **Measurement series** taken at different angles relative to the same loudspeaker or driver.
_Avoid_: Frequency sweep

**Display settings**:
Choices about how a view presents its **Traces**, such as zoom, phase wrapping or temporary smoothing. They leave the underlying values unchanged.
_Avoid_: Analysis settings

**Single-path measurement**:
A **Measurement** of one **Measurement path**, from one output to one input.
_Avoid_: Single-channel measurement

## Projects

**Project**:
A collection of **Recordings**, **Measurements**, **Traces**, settings and related work. A **Project** exists before it is first saved and may span many sessions.
_Avoid_: Session

**Project folder**:
A user-defined collection of related items in a **Project**. Moving an item between folders leaves its **Sources** and dependencies unchanged.
_Avoid_: Processing group

**Duplicate**:
The action of creating an independently editable copy of a derived **Result** that still follows the same **Sources**.
_Avoid_: Freeze

**Freeze**:
The action of keeping a **Result** at its current values, with a record of how it was produced. Later changes to its **Sources** leave those values unchanged.
_Avoid_: Duplicate

**Project sample rate**:
The sample rate required for new **Recordings** in a **Project**. Each **Recording** retains its actual sample rate when the project setting changes.
_Avoid_: Global sample rate
