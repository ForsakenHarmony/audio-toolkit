# Audio Toolkit

Audio Toolkit supports acquiring, analyzing, and transforming acoustic and electrical measurements for loudspeaker development and sound-system tuning.

## Measurement

**Acquisition**:
One execution of a configured playback and recording operation.
_Avoid_: Measurement, capture

**Capture**:
Immutable recorded samples together with the acquisition and stimulus metadata needed to interpret them. A capture may contain one or more recorded channels.
_Avoid_: Recording, raw measurement

**Measurement**:
A durable result derived from a capture. Measurements retain their relationship to the source capture from which they were produced.
_Avoid_: Capture, acquisition

**Trace**:
One plottable representation of measurement data, such as an impulse response or magnitude response.
_Avoid_: Graph, measurement

**Single-path measurement**:
A measurement made by exciting one output and recording one input. This describes the exposed workflow, not a single-channel limitation in the underlying capture model.
_Avoid_: Single-channel measurement

**Measurement path**:
A specific relationship between an excitation output and a recorded input.
_Avoid_: Channel

## Projects

**Project**:
The saved container for captures, measurements, traces, and related work. A project may span many periods of work.
_Avoid_: Session

**Project sample rate**:
The preferred sample rate for new acquisitions in a project. Each capture retains its actual sample rate, even when it differs from the project's preference.
_Avoid_: Global sample rate
