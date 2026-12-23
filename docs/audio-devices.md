# Choosing an audio interface

Open **Audio setup** by clicking the device name in **Capture** or in the title bar. You can also choose **Settings → Audio device…**. The host, devices and project rate are shared by all layouts.

1. Choose a host and project rate. **Fake audio** is the default and is the only host that can run a sweep for now.
2. Choose **Audio device** for a shared device. If the interface has separate entries, use **Input device** and **Output device**. Turn on **Separate entries** when the host offers both arrangements. **Supported formats** shows what each selected device reports.
3. Close the menu and choose **Input channel** and **Output channel** in **Capture**. These choices determine the measurement path for the sweep. Hardware routes are checked against the project rate, and **Capture sweep** stays disabled for hardware until playback and recording are implemented.

An unavailable pairing still lets you select each device’s channels at the project rate. Changing the rate rechecks the selected channels. Channel numbers start at 1 in Capture and 0 in the library.

Use **Rescan** after connecting or removing hardware. The current list stays visible until the scan finishes. Audio Toolkit then clears hardware device and channel choices and keeps the project rate. Device IDs identify entries in this scan and can change between launches. Discovery queries capabilities only. On ALSA, CPAL briefly opens direct hardware PCMs to query their parameters. Audio Toolkit lists other entries without probing them because some plugins can leak file descriptors on a failed open and block later hardware access. Audio Toolkit builds no streams and plays no audio.

Discovery runs on a dedicated thread. The workspace receives device metadata only. If a driver stops responding, **Rescan** stays disabled until the scan finishes. You can still change the project rate, switch to **Fake audio** and run a simulated sweep. Closing the workspace does not wait for the driver.

## How CPAL 0.18.2 identifies devices

- [CoreAudio](https://docs.rs/crate/cpal/0.18.2/source/src/host/coreaudio/macos/device.rs) supplies a device UID. Choose a single duplex device. Separate UIDs cannot establish shared hardware. Audio Toolkit rejects entries marked aggregate or virtual. CPAL 0.18.2 reports an unknown interface type for non-aggregate macOS devices. Confirm the physical interface independently and avoid software loopbacks.
- [ALSA](https://docs.rs/crate/cpal/0.18.2/source/src/host/alsa/enumerate.rs) lists hardware PCMs alongside aliases and plugins. Choose direct hardware entries with the same card index or exactly matching symbolic card IDs. For example, [ALSA reads `01` and `1` as the same index](https://github.com/alsa-project/alsa-lib/blob/master/src/control/cards.c#L137-L155). The entries `hw:CARD=PCH,DEV=0` and `hw:CARD=PCH,DEV=2` share the symbolic ID `PCH`. This ID is distinct from the device display name. CPAL provides no mapping between `PCH` and a numeric index. If the entries mix the two forms, select matching numeric entries instead. The default PCM can route to different devices and `plughw` can convert rates.
- [WASAPI](https://docs.rs/crate/cpal/0.18.2/source/src/host/wasapi/device.rs) exposes a capture endpoint and a render endpoint. Each has its own ID from `IMMDevice::GetId`. The description provides a direction and display metadata, including a possible driver name. CPAL exposes no common physical identifier for these endpoints. **WASAPI sweep routing is disabled** until CPAL can establish a common hardware identity. A future pairing must require the same verified interface identifier on both entries and the correct direction on each. Matching names, driver strings, rates or parts of endpoint IDs cannot prove this. Recording a render endpoint through playback loopback would capture the system mix instead of the microphone.

## What a compatible route guarantees

`devices::discover` returns metadata. `Host::route` checks each direction against one advertised PCM configuration covering the requested channel, exact project rate and known buffer limits. The limits are in frames. Missing, unknown or invalid limits leave the route unavailable. There is no fallback rate or resampling.

A successful check cannot establish clock alignment or guarantee that a busy device will open. Recheck the route before starting a sweep. Hardware acceptance remains separate for [CoreAudio](https://github.com/ForsakenHarmony/audio-toolkit/issues/21), [WASAPI](https://github.com/ForsakenHarmony/audio-toolkit/issues/22) and [ALSA](https://github.com/ForsakenHarmony/audio-toolkit/issues/23).

## Headless duplex sweeps

The Measurement app still runs sweeps only with fake audio. Run `SweepCapture::run` on a worker. On ALSA, pass `CpalBackend::default()`. On macOS, independently verify that the CoreAudio UID belongs to one physical interface, then pass `CpalBackend::with_verified_core_audio_uid(uid)`. The default backend rejects unknown interface types on CoreAudio. Confirmation applies only to that UID. Preparation looks up both selected IDs again, checks the route and opens the same handles it queried.

When several layouts match, selection favors higher PCM precision up to 32 bits and prefers floating point at equal precision. Output requires at least 16 bits because an 8-bit output would convert the entire −60 dBFS sweep to silence. Each stream requests the exact project rate and a fixed period of 256 frames, adjusted to the advertised range. Preparation rejects periods above 8192 frames, excessive queue sizes and a negotiated period different from the request. CPAL provides the configured sample rate and a buffer size query. It cannot measure the oscillator frequency. Callback lengths can vary independently of the reported period.

The coordinator routes the generated sweep to one output. The signal travels through the output queue, interface, system under test and input interface. Input collection retains the selected channel from the lead-in through the tail. Each native sample carries its own full-scale flag through the queue so that splitting a callback across worker blocks preserves the warning on the right channel and block.

The worker starts output first and waits for a silent callback before starting input. Once the first input arrives, playback consumes a silent prefill followed by the routed blocks. The prefill covers at least 1024 frames, two periods of the slower direction and 10 ms at the project rate. The recording adds the input frames already captured when the prefill starts to that frame count for a lower bound on delay. Allow additional tail for startup, hardware latency and the response. Each queue holds four times the prefill.

The coordinator announces the sweep length and silent tail before playback. Capture fails if the remaining input cannot cover the remaining stimulus, including any queued prefill. Otherwise the output callback can finish the silent tail, including part of a native buffer. Each worker wait for output startup, input or the final tail has a one-second timeout and checks for Stop. Stop before `Finishing` discards the recording. Closing the streams after that transition preserves it.

The generated sweep is the timing reference. The first input timestamp marks capture and the first output timestamp marks predicted playback of the start of the prefill. CPAL uses the host clock on CoreAudio and a stream-relative origin on ALSA. The adapter stores each timestamp relative to its own CPAL origin and never subtracts timestamps across streams.

Timestamp clocks describe when callbacks and samples occur. The converters’ sample clocks determine how fast samples arrive and leave. Even two ALSA PCMs on one card can drift apart. Equal nominal rates and matching frame counts cannot establish synchronization. Timing remains uncalibrated.

Under [ADR-0005](adr/0005-separate-input-collection-from-playback.md), each direction has its own callback, queue and clock. A later input-only workflow can drain input without opening playback. An independent generator can feed output without waiting for input. The startup gate, paired exchanges, shared failure handling and coordinated stop belong to this finite sweep.
