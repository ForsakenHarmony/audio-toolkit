# Separate input collection from playback

A live measurement can use music from a mixing console while Audio Toolkit has no output device open. A signal generator can play noise while nobody is measuring. A sweep needs both directions for a fixed time. Each workflow decides which signals it needs and which operations it owns.

## Audio workflows

Use this table when adding a workflow or changing the audio API. “Generated output” means audio played by Audio Toolkit. “Reference” is the signal that analysis compares with the measured input.

| Workflow | Input | Generated output | Reference |
| --- | --- | --- | --- |
| Sweep | Microphone | Sweep | Generated sweep |
| Live RTA | Microphone | None | None |
| Live transfer function | Microphone + mixer feed | None | Mixer feed |
| Live transfer function | Microphone | Pink noise | Virtual loopback |
| Live transfer function | Microphone + electrical loopback | Pink noise | Electrical loopback |
| Signal generator | None | Pink noise | None |

These are example routings. Only the finite sweep is implemented in the first milestone. A real-time analyzer (RTA) can keep running while a separate generator starts or stops.

## What belongs to each operation

- **Input collection** retains selected channels in order, preserving frame alignment, device identity, channel indices and descriptions. Labels such as “mixer feed” describe the setup and have no effect on processing. An input-only operation can run without opening an output device or generating silence.
- **Playback** owns the generator and its output routing. A virtual loopback copies the outgoing samples after level and routing changes, before they reach the device.
- **Analysis** assigns measurement and reference roles to channels. An electrical loopback can supply the measured response in an interface check or the reference signal in a live transfer function. Changing that choice leaves the recording intact.
- **Sweep capture** coordinates duplex I/O. It owns playback and recording together, so Stop cancels both. A completed sweep keeps the generated samples, settings and output channel together for [analysis retries](0003-retain-recordings-independently-of-analysis.md).

## Timing and live control

Equal sample rates and block lengths alone cannot establish synchronization. Keep timing information with the samples. With a virtual loopback, the measured delay can include computer and interface latency. For a two-input sweep, the generated sweep can still drive deconvolution while a recorded electrical loopback sets time zero.

For live measurement, keep input, playback and analysis independently controllable through the headless coordinator. Stopping playback leaves independent monitoring running. If a reference disappears or a stream drops frames, discard affected analysis windows until contiguous signals are available again. **Capture live** keeps the audio and settings that produced the current result while monitoring continues.

Before adding the hardware backend, decide how it exposes input-only, output-only and duplex operations and reports timing across their clocks. The sweep's paired block exchange applies to duplex I/O. The [live milestone](../roadmap.md#milestone-3-measure-a-live-transfer-function) covers shared monitoring and retention of recent audio.
