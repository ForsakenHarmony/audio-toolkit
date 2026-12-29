# Choosing an audio interface

Open **Audio setup** by clicking the device name in **Capture** or in the title bar. You can also choose **Settings → Audio setup**. The host, devices and project rate are shared by all layouts.

1. Choose a host and project rate. The first project starts with **Fake audio**. It runs a simulated sweep without opening streams.
2. Choose **Audio device** for a shared device. If the interface has separate entries, use **Input device** and **Output device**. Turn on **Separate entries** when the host offers both arrangements. **Supported formats** shows what each selected device reports.
3. Close Audio setup and choose **Input channel** and **Output channel** in **Capture**. These choices determine the measurement path for the sweep. **Capture sweep** stays disabled if the devices or channels cannot be used together at the project rate.
4. Check the output channel and playback peak before choosing **Capture sweep**. The default is −30 dBFS. The app sends silence to all other output channels. [PipeWire](#native-pipewire-on-linux) can remix those channels and requires manual confirmation. **C** starts a simulated sweep only.
5. Choose **Stop sweep** to cancel. The status bar keeps progress and **Stop sweep** visible even if the Capture tile is hidden. Cancellation discards partial samples. Once the status reads **Finishing**, the recording is complete and stays in the project.

### Reuse a setup

New projects remember the last valid host, devices, channels and project rate on this computer. You can configure them without running a sweep. Each new project starts with the default playback peak. Changing the project rate leaves earlier recordings at their original rates.

If **Saved routing** appears in **Audio setup**, compare it with **Available devices**. Hover over a saved device to check its ID. Select a compatible device and choose **Restore routing** to use the saved channels and rate. To pick a different hardware route, choose **Set up manually** first. This keeps the host and project rate and clears both hardware device selections.

You can inspect recordings with the interface disconnected. Neither opening a project nor restoring its route plays audio.

Audio Toolkit can match a unique CoreAudio device UID and name after checking its channels and rate. Select the devices again on ALSA, PipeWire and WASAPI because their IDs can refer to a different connection. PipeWire also requires a fresh check of the ports and sample rate.

### Stop and troubleshoot a sweep

After Stop, **Sweep cancelled** appears in the center of the status bar. If setup or streaming fails, the same area shows a short reason such as **Input device unavailable**. Hover over the message for the failed operation, route, device IDs and full error. Screen readers can access the same details. Check the settings, rescan if the device disconnected, then choose **Capture sweep** again. Earlier recordings stay in the project.

**Clip** means the selected input reached full scale. Click it to clear the meter. **Possible input clipping** stays in the Inspector for that recording, including after an analysis retry or another sweep. A full-scale sample alone cannot confirm distortion.

On macOS, if the input stays silent, check **System Settings → Privacy & Security → Microphone**. Allow access for Audio Toolkit or the app you used to launch it. This permission also applies to line inputs.

An unavailable pairing still lets you select each device’s channels at the project rate. Changing the rate rechecks the selected channels. Channel numbers start at 1 in Capture and 0 in the library.

Use **Rescan** after connecting or removing hardware. The current list stays visible until the scan finishes. Audio Toolkit then clears hardware device and channel choices and keeps the project rate. Device IDs identify entries in this scan and can change between launches. Discovery queries capabilities only. On ALSA, CPAL briefly opens direct hardware PCMs to query their parameters. Audio Toolkit lists other entries without probing them because some plugins can leak file descriptors on a failed open and block later hardware access. Discovery builds no streams and plays no audio.

If a direct ALSA device is busy during discovery, you can still select it in **Audio setup**. The affected direction has no channels until Audio Toolkit can read its formats. Stop other audio using the device, choose **Rescan**, then select the device again. If PipeWire manages the interface, you can also try the [native PipeWire host](#native-pipewire-on-linux).

Only one window can scan devices at a time. During a scan or a hardware sweep, **Rescan** is disabled in every window. If you open **Audio setup** for the first time in another window, its scan starts automatically when the hardware is free.

A scan runs on a dedicated thread. You can close its window without waiting for the driver. If the driver stops responding, hardware sweeps and further scans stay blocked in all windows until the scan finishes. You can still change the project rate, switch to **Fake audio** and run a simulated sweep. If **Saved routing** appears, choose **Restore routing** to reuse compatible channels or **Set up manually** to choose new ones.

When you close the recording window during a sweep, Audio Toolkit waits for the audio stream to close. On macOS, choosing **Quit Audio Toolkit** in the application menu or pressing **Cmd+Q** also waits for the stream. An unresponsive driver can delay these actions. System shutdown can bypass this cleanup.

## Native PipeWire on Linux

Linux builds link both ALSA and the [PipeWire client library](https://docs.rs/crate/cpal/0.18.2) (0.3.53 or newer). Install the [build dependencies](../README.md#run) and keep both runtime libraries installed. Native discovery needs a running PipeWire server with audio nodes accessible to your user. After starting the server, choose **Rescan**. If discovery fails, you can still choose **ALSA** and inspect direct `hw` devices. Audio Toolkit never switches hosts for you or probes the ALSA `pipewire` plugin.

### Run an experimental sweep

**A confirmed sweep plays real audio.** PipeWire can change links, mix channels or convert rates without notifying the app. Start with the amplifier turned down. Check the physical return and disconnect unintended destinations before enabling playback. Leave capture disabled if you cannot check the route.

1. Select the interface’s **Pro Audio** profile in the system audio settings. Run `wpctl status` to find its ID under **Devices**. Run [`pw-cli enum-params <device-id> Profile`](https://docs.pipewire.org/page_man_pw-cli_1.html) with that numeric ID and check the active profile name for `pro-audio`.
2. In **Audio setup**, rescan, choose **PipeWire**, set the project rate and select a physical source and sink on the same interface. In **Capture**, choose the input and output channels and playback peak. Check the hardware mixer, interface rate and graph rate.
3. Reopen **Audio setup**, check the displayed channels and level, then turn on **I checked the ports and sample rate**. Choose **Capture sweep**. Escape stops the sweep. Changing settings, rescanning or a capture failure clears confirmation. After external changes, rescan even if the device names stayed the same.
4. During a low-level test, use [`pw-link -l`](https://docs.pipewire.org/page_man_pw-link_1.html) to follow the actual ports. Check that the input comes from capture ports and the sweep reaches only the intended playback channel. In [`pw-top`](https://docs.pipewire.org/page_man_pw-top_1.html), compare the driver’s RATE with the FORMAT rates of the streams and interface nodes. Stop if the links or rates differ from what you expect.

In [Pro Audio mode](https://docs.pipewire.org/page_man_pipewire-props_7.html), PipeWire treats nodes from the same device as sharing a clock. This avoids adaptive resampling between those nodes. Conversion can still occur elsewhere, including between a client and the graph. Matching displayed rates and links are useful evidence, but cannot prove a conversion-free path throughout the sweep. **Inspector** keeps the warning with each recording. The generated sweep is the timing reference and the delay includes buffering.

### What the app checks

[CPAL’s device implementation](https://docs.rs/crate/cpal/0.18.2/source/src/host/pipewire/device.rs) identifies nodes by name. Audio Toolkit requires unique IDs and ALSA source and sink factories with direct `hw:` paths on the same card. Defaults, sink monitors and nodes without that evidence cannot qualify. Some hardware profiles omit these properties. Conflicting known interface types also block capture. Even matching paths cannot establish physical identity or the active profile.

A PipeWire path can specify a card alone or include a PCM device number. For example, `hw:2` uses the [configured ALSA device](https://github.com/alsa-project/alsa-lib/blob/master/src/conf/alsa.conf#L158-L197) on card 2, while `hw:2,0` explicitly names device 0. For a symbolic ID such as `hw:Studio_1`, Audio Toolkit needs the corresponding link under `/proc/asound` to resolve the card number. It checks the original path and the resolved card again before capture. A change to the configured default behind an unchanged path may go undetected.

Before opening streams, the app checks both IDs, reported interface types, PCM paths, channel selections, formats, project rate and buffer bounds against the confirmed route. When local ALSA control metadata is visible, the app also checks the card registration for replacement. Without that metadata, a reused card number and node name can hide a reconnect. A profile change may also reuse them.

**Reported stream formats** shows the intersection of allowed rates and CPAL’s reported rate for each node. CPAL can derive that rate from node settings, a latency hint or the graph default. A mismatch blocks capture. Use [`pw-metadata -n settings`](https://docs.pipewire.org/page_man_pipewire_1.html) to check `clock.rate`, `clock.allowed-rates` and `clock.force-rate`. Set the graph default (`clock.rate`) to the project rate and include that rate in `clock.allowed-rates`. If a node reports a rate outside the list, **Unavailable** shows the conflict. CPAL 0.18.2 does not read the forced rate. A graph forced to 44.1 kHz can still appear as 48 kHz in the app. Check the running graph with `pw-top` and rescan after changing settings.

The formats and buffer ranges can still reflect CPAL conversion options and graph quantum limits. The initial stream buffer size can reflect the request before the first callback reports the live quantum. A reported stream failure discards partial input. CPAL may miss a dropout, so a completed recording alone cannot establish uninterrupted playback.

[CPAL](https://docs.rs/crate/cpal/0.18.2/source/src/host/pipewire/stream.rs) targets an explicit node by serial and sets [`DONT_RECONNECT`](https://docs.pipewire.org/group__pw__stream.html) for that stream. It checks the negotiated client format and can report disconnection or invalidation. It cannot confirm which physical ports the session manager linked or reliably detect a silent relink. Disabling automatic connection leaves ports unlinked.

The [PipeWire properties](https://docs.pipewire.org/page_man_pipewire-props_7.html) `resample.disable` and `stream.dont-remix` control conversion, while `node.dont-fallback` and `node.dont-move` restrict routing. CPAL 0.18.2 cannot require these settings or verify their effect across the graph. Even equal nominal rates can involve adaptive resampling between clocks.

The [proposed upstream CPAL extension](pipewire-capture.md) describes the additional checks needed for verified capture. [#66](https://github.com/ForsakenHarmony/audio-toolkit/issues/66) tracks physical loopback independently of [direct ALSA](https://github.com/ForsakenHarmony/audio-toolkit/issues/23).

## How CPAL 0.18.2 identifies devices

- [CoreAudio](https://docs.rs/crate/cpal/0.18.2/source/src/host/coreaudio/macos/device.rs) supplies a device UID. Choose one duplex device for both directions. You can deliberately select an internal loopback. A shared UID alone cannot establish that the device is physical. Aggregate devices and separate UIDs are unsupported. Use a cable and a physical interface for hardware acceptance.
- [ALSA](https://docs.rs/crate/cpal/0.18.2/source/src/host/alsa/enumerate.rs) lists hardware PCMs alongside aliases and plugins. Choose direct hardware entries with the same card index or exactly matching symbolic card IDs. For example, [ALSA reads `01` and `1` as the same index](https://github.com/alsa-project/alsa-lib/blob/master/src/control/cards.c#L137-L155). The entries `hw:CARD=PCH,DEV=0` and `hw:CARD=PCH,DEV=2` share the symbolic ID `PCH`. This ID is distinct from the device display name. CPAL provides no mapping between `PCH` and a numeric index. If the entries mix the two forms, select matching numeric entries instead. The default PCM can route to different devices and `plughw` can convert rates.
- [WASAPI](https://docs.rs/crate/cpal/0.18.2/source/src/host/wasapi/device.rs) supplies the direction and a separate [opaque endpoint ID](https://learn.microsoft.com/en-us/windows/win32/coreaudio/endpoint-id-strings) for each device. Choose a capture input and a render output on one external USB audio interface. Playback loopback would record the Windows mix instead of the microphone.

### How Windows pairing works

CPAL does not expose a common hardware ID. Audio Toolkit uses the complete CPAL endpoint ID to look up the present Plug and Play device at `SWD\MMDEVAPI\<endpoint ID>` through the [Windows Runtime device information API](https://learn.microsoft.com/en-us/uwp/api/windows.devices.enumeration.deviceinformation.createfromidasync). This lookup depends on the Windows device tree layout. Only CPAL enumerates audio devices, queries formats and opens streams.

Both endpoints must have the same direct [connection parent](https://learn.microsoft.com/en-us/windows/apps/develop/devices-sensors/device-information-properties) in the USB media class. Windows must report the endpoints and parent as present because it can retain records for disconnected devices. Both must report that parent's nonzero [container ID](https://learn.microsoft.com/en-us/windows-hardware/drivers/install/overview-of-container-ids). Windows can [group different units together](https://learn.microsoft.com/en-us/windows-hardware/drivers/install/avoiding-device-container-conflicts) if their firmware reuses a serial number or container ID. The computer's own container can also include unrelated devices. A container alone cannot verify a pair.

**Audio setup** shows an explanation below the device choices if Windows reports different interfaces or cannot verify the pair. Missing properties, separate parent devices, the computer's container and other bus types leave routing disabled. Names, driver strings, rates and fragments of endpoint IDs play no part in pairing. For a rate error, check the Windows playback mix rate. CPAL advertises additional playback rates that would require automatic conversion. Audio Toolkit excludes these rates.

## What a compatible route guarantees

`devices::discover` returns metadata. `Host::route` checks each direction against one advertised PCM configuration covering the requested channel, exact project rate and known buffer limits. The limits are in frames. Missing, unknown or invalid limits leave the route unavailable. The app never substitutes a rate or resamples the sweep. PipeWire can still convert audio in the graph.

A successful check cannot establish clock alignment or guarantee that a busy device will open. Before opening streams, the capture worker looks up the selected device IDs again and rechecks the channels and project rate. A failed check ends the attempt without switching devices or rates. Hardware acceptance remains separate for [CoreAudio](https://github.com/ForsakenHarmony/audio-toolkit/issues/21), [WASAPI](https://github.com/ForsakenHarmony/audio-toolkit/issues/22) and [ALSA](https://github.com/ForsakenHarmony/audio-toolkit/issues/23).

On CoreAudio, opening the streams can change the device rate. Some interfaces have fewer channels at higher rates. Before playback, the worker checks the active rate and channel counts again. If they changed from the requested configuration, choose **Rescan** and select channels available at that rate.

## Headless duplex sweeps

For PipeWire, check the ports and rate manually before proceeding. Pass the selected `Host::route` result to `CpalBackend::with_route` and run `SweepCapture::run` on a worker. Preparation looks up both selected IDs again, checks that the route still matches and opens the same handles it queried. Discard the route on rescan or device change.

On Windows, preparation repeats the lookup and compares the endpoint IDs, parent instance, container, parent arrival time (`DEVPKEY_Device_LastArrivalDate`), channels and layouts before opening either stream. A reconnect can reuse endpoint IDs. These properties describe the current connection as reported by Windows. They cannot detect a driver that silently substitutes hardware without reporting a change. Physical loopback verification remains in [#22](https://github.com/ForsakenHarmony/audio-toolkit/issues/22).

ALSA can reuse a card index or symbolic ID after a reconnect. Discovery compares the inode and change time of each card’s control node under `/dev/snd` before listing devices and after querying their capabilities. It skips entries that changed during the scan. The worker checks this identity again before opening the streams and before playback. If the node changes, choose **Rescan** and select the route again.

On ALSA, [CPAL 0.18.2](https://docs.rs/crate/cpal/0.18.2/source/src/host/alsa/mod.rs) can fall back to the opposite byte order. It exposes the same sample format for both orders and passes the PCM bytes through. A byte swap can turn a quiet sweep into nearly full-scale output. Before starting either stream, the worker checks the [kernel’s PCM metadata](https://github.com/torvalds/linux/blob/master/sound/core/pcm.c) under `/proc/asound` for both directions. It requires a unique prepared substream owned by the opening thread, the native format, the selected channel count and the exact rate. Missing, ambiguous or mismatched metadata stops setup without playback. CPAL alone configures and operates the streams.

When several layouts match, selection favors higher PCM precision up to 32 bits and prefers floating point at equal precision. Output requires at least 16 bits because an 8-bit output would convert the entire −60 dBFS sweep to silence. Each stream requests the exact project rate and a fixed period of 256 frames, adjusted to the advertised range. Preparation rejects periods above 8192 frames, excessive queue sizes and a reported initial period different from the request. PipeWire can report the requested size before the first callback, so Inspector labels that value **Requested buffer**. CPAL provides the configured sample rate and a buffer size query. It cannot measure the oscillator frequency. Callback lengths can vary independently of the reported period.

The coordinator routes the generated sweep to one output. The signal travels through the output queue, interface, system under test and input interface. Input collection retains the selected channel from the lead-in through the tail. Each native sample carries its own full-scale flag through the queue so that splitting a callback across worker blocks preserves the warning on the right channel and block. The test uses the endpoints of the advertised integer format. A converter supplying 24 significant bits in a 32-bit sample may never reach the positive 32-bit endpoint. CPAL does not expose a separate count of significant bits. For floating-point input, Clip detects magnitudes of 1 or more. An upstream conversion can map a positive integer endpoint to just below 1 and leave Clip unlit.

The worker starts output first and waits for a silent callback before starting input. Once the first input arrives, playback consumes a silent prefill followed by the routed blocks. The prefill covers at least 1024 frames, two periods of the slower direction and 10 ms at the project rate. The recording reports a minimum delay equal to the prefill length plus the frames already captured when prefill starts. CPAL’s device latency predictions help check coverage but can overestimate the actual delay. Allow additional tail for startup, hardware latency and the response. Each queue holds four times the prefill.

The coordinator announces the sweep length and silent tail before playback. Each input callback checks that the remaining recording can cover the outstanding stimulus, including queued prefill. Each output callback through the last stimulus block also checks when CPAL expects the device to play it. If either check fails, the backend reports late playback and discards the recording. Otherwise the output callback can finish the silent tail, including part of a native buffer.

The coordinator publishes the last input peaks before waiting for queued output. The progress snapshot retains the last block’s peaks even after cancellation. The desktop clears both meter bars when recording ends and keeps **Clip** lit for any unacknowledged full-scale hit on the selected input.

The worker checks for Stop while waiting for output startup, input and the final tail. The timeout is one second or the duration of a full queue plus one prefill at the project rate, whichever is longer. Stop before `Finishing` discards the recording. Closing the streams after that transition preserves it.

The generated sweep is the timing reference. The first input timestamp marks capture and the first output timestamp marks predicted playback of the start of the prefill. CoreAudio uses the host clock for both directions. On WASAPI, [CPAL timestamps](https://docs.rs/crate/cpal/0.18.2/source/src/host/wasapi/stream.rs) use the Windows performance counter for both directions, with 100 ns resolution. The backend measures each playback prediction from the first capture timestamp, allowing at least the number of frames already captured.

On ALSA each stream has its own origin. PipeWire uses the same conservative calculation because CPAL can fall back to per-stream timestamps. The backend counts input time from the first capture to the latest input callback, allowing at least the frames already captured. At each output callback the backend compares that input time with the previous estimate advanced by elapsed time on the output clock. It keeps the later estimate at nanosecond precision and adds the current predicted device delay. The recording retains the original prefill timestamp. These checks use differences within each stream. They cannot measure the gap between callbacks on separate clocks or guarantee that the hardware follows a prediction.

The coverage check rounds partial frames up after allowing for arithmetic rounding (2 ns on CoreAudio and WASAPI, 3 ns on ALSA and PipeWire). Timestamp clocks describe when callbacks and samples occur. The converters’ sample clocks determine how fast samples arrive and leave. Even two ALSA PCMs on one card can drift apart. Equal nominal rates and matching frame counts cannot establish synchronization. Timing remains uncalibrated.

Under [ADR-0005](adr/0005-separate-input-collection-from-playback.md), each direction has its own callback, queue and clock. A later input-only workflow can drain input without opening playback. An independent generator can feed output without waiting for input. The startup gate, paired exchanges, shared failure handling and coordinated stop belong to this finite sweep.
