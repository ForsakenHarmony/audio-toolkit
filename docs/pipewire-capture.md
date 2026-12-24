# Proposed CPAL extension for PipeWire capture

[Audio Toolkit #65](https://github.com/ForsakenHarmony/audio-toolkit/issues/65) needs a way to ask for a specific physical signal path and learn when that path no longer holds. The first target is a single Linux audio interface with a hardware capture source and playback sink. A sweep travels from one output through the system under test to one input. The generated sweep is the timing reference. The measured delay includes buffering and remains uncalibrated.

## What can ship without a fork

The published CPAL crate supports [experimental sweeps after manual confirmation](audio-devices.md#native-pipewire-on-linux). Verified capture requires a released CPAL version that can enforce the contract below. The API names here are proposals.

CPAL 0.18.2 exposes an automatic connection switch. Its public device and stream types lack the node roles, live links and rate conversion state that a downstream Rust extension trait would need. A [custom host](https://docs.rs/crate/cpal/0.18.2/source/src/host/custom/mod.rs) would require Audio Toolkit to implement platform audio calls itself, contrary to the [project constraints](roadmap.md#engineering-constraints).

Propose the following additions through [CPAL’s backend extension discussion](https://github.com/RustAudio/cpal/discussions/1334). Coordinate with the [stream properties proposal](https://github.com/RustAudio/cpal/pull/1329) and the [channel API discussion](https://github.com/RustAudio/cpal/discussions/1412). A property setter alone cannot confirm which links the server created. The two directions can still use separate callbacks under [ADR-0005](adr/0005-separate-input-collection-from-playback.md).

## Proposed upstream contract

Expose the inspection methods on the concrete PipeWire device and stream. Keep the constraint on the stream builder so cloning a device does not change how another caller opens it. An illustrative Rust API would look like this.

```rust
// Proposed methods on the device, builder and stream respectively.
fn device_snapshot(&self) -> Result<DeviceSnapshot, Error>;
fn require_direct_route(self, target: DeviceSnapshot, ports: &[PortId]) -> Self;
fn active_route(&self) -> Result<ActiveRoute, Error>;

// On the output callback info, then on the output stream.
fn mark_final_frame(&self, frame_in_buffer: usize) -> Result<(), Error>;
fn playback_complete(&self) -> Result<bool, Error>;
```

The builder copies the requested port order. An unsupported request fails at build time. An active route is a snapshot for the worker to inspect after silent startup. The stream retains responsibility for enforcing it until close. Use the existing error callback for invalidation. Do not silently skip a PipeWire-specific builder hook on a different host.

| Operation | CPAL supplies | Audio Toolkit requires |
| --- | --- | --- |
| Inspect a device | A snapshot with server instance, node serial, role, physical device identity, port identities and positions, and the origin of rate and buffer information | One unambiguous hardware parent for both directions. Exclude defaults, monitors, application streams, virtual nodes and unknown provenance. A card name or shared clock alone is insufficient. |
| Prepare a stream | An opt-in PipeWire builder that takes the snapshot, exact ports and format, and rejects unsupported constraints | Resolve the same device and port identities again. Recheck channels, format, project rate and buffer bounds before opening either direction. A rescan or a restarted server invalidates the previous selection. |
| Inspect the live route | The effective links, channel map, client and hardware formats, graph rate, clock relationship, conversion state and observed quantum while the stream runs in silence | Require the selected links only, both directions at the project rate, no adaptive resampling or remixing, and compatible observed periods. Reject missing evidence or a timeout. |
| Guard a running stream | A stream-bound validity check and typed errors for loss or change until the device plays the final frame | Silence invalid output, stop both directions, release the handles and discard incomplete samples. Never resolve a replacement default. |
| Confirm playback | A callback-safe marker for the final frame and a completion result covering graph and device latency. Return a typed error if completion cannot be established. | Mark the last frame of the tail, even when it falls inside a callback buffer. Keep supplying silence while the worker waits for completion or Stop. |

### Enforcement inside CPAL

1. Start inactive with explicit node serials and channel positions. Reject implicit targets. Require [routing and conversion controls](https://docs.pipewire.org/page_man_pipewire-props_7.html) including no fallback, movement, reconnection, resampling or remixing. Check effective policy after client and session-manager overrides.
2. Where supported, create [links with explicit ports](https://docs.pipewire.org/page_module_link_factory.html). Verify the graph while output is silent, including the hardware nodes. Matching client rates alone miss conversion between the graph and hardware. A requested buffer size can also precede the first observed quantum.
3. Subscribe to node, port and link changes off the audio callback. Reject unexpected links before playback and signal invalidation to both callbacks on the first change. Session-manager settings cannot guarantee that another authorized client will never edit the graph. A block might reach the changed route before notification. Preventing that would require server-side enforcement whose feasibility is unproven.
4. Accept one zero-based frame index within the current callback buffer. Record the marker without blocking or allocating. Reject duplicate or invalid markers. On the worker, `playback_complete` returns false while playback is pending and true only when the marked frame has played and the route remained valid through that frame. A latency estimate alone cannot establish completion.
5. Invalidate the affected stream on link removal or addition, node or profile replacement, rate or channel changes, incompatible quantum, an xrun or server loss. Deliver the original CPAL cause to the worker. End the guard only after draining and checking validity through the last played frame.

## Adoption and verification

In `audio-toolkit-cpal`, retain snapshot data on the selected route. Keep live guards with the worker’s stream handles. Today the first input callback releases queued output. Add a separate worker-controlled gate for PipeWire. Until both routes pass inspection, render silence without consuming queued samples and discard startup input before counting frames or establishing timestamps. Bound the wait and honor Stop. Release the prefill and lead-in only after verification.

Today `drain_output` returns when the output callback renders the final frame. The graph and device may still hold buffered audio. For verified capture, CPAL must report playback completion after that latency. Keep the route guard active until then and fail the capture if completion cannot be confirmed within a bounded wait. Account for queued frames and graph and device latency in the timeout. Honor Stop throughout the wait.

Preserve the selected channel identities, actual rate, frame counts, generated samples, available timestamps and minimum delay. Enter `Finishing` only after the guarded drain succeeds. Stop before `Finishing` discards the recording. Later cleanup leaves it intact.

Test the upstream contract with an isolated server and controlled graph changes. Include a permitted pair, a sink monitor, two matching device names on different interfaces, changed port order, graph rate mismatch, adaptive conversion at equal nominal rates, default changes, link replacement during playback and loss during drain. Test a marker in the middle of a buffer followed by silence, a completion timeout and Stop during device latency. Check for silence until verification and after invalidation. Measure the interval between a link change and detection. A virtual graph can exercise routing and invalidation but cannot prove physical device identity. Keep [physical loopback acceptance](https://github.com/ForsakenHarmony/audio-toolkit/issues/66) separate.
