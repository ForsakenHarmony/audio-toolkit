# Audio Toolkit

Audio Toolkit is a Rust desktop workspace for loudspeaker development and system tuning. The Measurement workspace starts empty. Both the application and demo run without opening audio devices.

## Run

Use Rust 1.100 or newer. Run `cargo run` from the repository root to open Measurement with empty Magnitude and Impulse plots and a Capture tile. Choose **No project → New project…** to give the project a name. Click **+** to copy the layout and double-click a tab to rename it. Names and layouts last until you quit.

Choose **Capture sweep** or press **C** to run a five-second logarithmic sweep through fake audio. The default filtered return adds 10 ms of delay. During capture, choose **Stop sweep** or press **Esc** to cancel. Progress appears in the center of the status bar. The **Esc** shortcut on the left also responds to clicks, even when Capture is hidden.

Inspect the impulse and magnitude together when analysis finishes. Click the magnitude plot to unpin the cursor and move across the trace to inspect it. Use the Impulse header to zoom in on the return. Maximize a plot or close Capture from its **…** menu. When no sweep is running, press **Esc** to restore a maximized tile or use **Undo** to reopen a closed tile.

To try recovery, set **Tail** to 5 ms and capture again. The return extends past the recording. Restore the 500 ms tail and choose **Capture sweep** to record the full response.

Run `cargo run -p audio-toolkit-demo` to explore the simulated comparison workspace. Changes last until you quit.

In the demo, press Space to pause or C to keep the current measurement for comparison. Click a project row to select A and Shift-click another to select B. Drag the pane grips to rearrange the workspace.

See the [workspace guide](docs/workspace-port.md) for the other controls and the [glossary](GLOSSARY.md) for measurement terms.

Run `cargo run -p audio-toolkit-ui --example gallery` to open the component gallery. The standard and compact forms share values so you can compare their spacing with the same content.

## Desktop theme

[The shared Rust theme](crates/audio-toolkit-theme/src/lib.rs) defines colors, typography, corner radii and opacity for controls, panes and plots. Edit `THEME` and rebuild to change the appearance. Sizes use logical pixels.

## Workspace

| Crate | Responsibility |
| --- | --- |
| [audio-toolkit](crates/audio-toolkit/src/main.rs) | Starts the platform application and hands control to the GUI. |
| [audio-toolkit-gui](crates/audio-toolkit-gui/src/lib.rs) | Opens the Measurement workspace. |
| [audio-toolkit-measurement](crates/audio-toolkit-measurement/src/lib.rs) | Runs headless sweep capture and offline analysis with a deterministic fake audio backend. |
| [audio-toolkit-demo](crates/audio-toolkit-demo/src/lib.rs) | Supplies layout presets, pane content, comparison commands and simulated data. |
| [audio-toolkit-shell](crates/audio-toolkit-shell/src/lib.rs) | Manages layout tabs and provides native window integration, the project menu and the footer. |
| [audio-toolkit-plots](crates/audio-toolkit-plots/src/lib.rs) | Renders frequency and impulse plots from caller-supplied samples. |
| [audio-toolkit-tiling](crates/audio-toolkit-tiling/src/lib.rs) | Arranges panes and handles docking, resizing, tile actions and undo within each layout. |
| [audio-toolkit-theme](crates/audio-toolkit-theme/src/lib.rs) | Supplies the static theme and bundled fonts. |
| [audio-toolkit-ui](crates/audio-toolkit-ui/src/lib.rs) | Provides controls on top of GPUI Fast and GPUI Base. |

The demo supplies pane types, settings and presets to the tiling library. Tiling and plots use the shared theme. Tiling also uses UI controls. The libraries are independent of the GUI and executable.

## Headless capture

Run `cargo run -p audio-toolkit-measurement --example headless` to send a sweep through a simulated cable. The [example](crates/audio-toolkit-measurement/examples/headless.rs) recovers a 1 ms delay and a gain of 0.5.

A caller can run `SweepCapture::run` inline or on its own worker. A GUI or remote command handler can hold a clone of `CaptureControl` for that run, read `progress()` at its own pace and request `stop()`. Stop takes effect at block boundaries, including the one after the final block. Once the coordinator enters `Progress::Finishing`, Stop leaves the recording intact. The caller owns threading, command delivery and storage.

The duplex backend exchanges interleaved audio blocks. `SweepRecording` keeps the selected inputs in order and groups the output channel, stimulus settings and exact generated samples in `SweepPlayback`.

Each `RecordedInput` retains a `reached_full_scale` flag. The backend checks both integer endpoints or a finite floating-point magnitude of at least one before converting to `f32`. This matters because `i16::MAX` converts to slightly below one, while `i32::MAX - 1` rounds to one.

`SweepAnalysis` selects the response by device channel index. Use `measurement.channel(ChannelRole::Measurement)` to identify that input and `measurement.channel(ChannelRole::Reference)` to identify the output that carried the generated sweep. Timing and level are uncalibrated.

Read magnitude and phase from `measurement.transfer_function()`. Each point retains the complex ratio where defined and flags weak excitation. The impulse is a separate band-limited trace for inspecting arrivals. See [sweep analysis](docs/sweep-analysis.md) for the usable band, impulse scale and noise tolerances.

The [audio workflow table](docs/adr/0005-separate-input-collection-from-playback.md#audio-workflows) shows how inputs, playback and references fit together for sweeps and planned live measurements.

Capture rejects a tail shorter than the minimum round-trip delay reported by the backend. Hardware and acoustic delays can exceed that minimum. A successful capture alone cannot establish that the full response fits in the tail.

## Verify

Run `cargo test -p audio-toolkit-measurement` to exercise the sweep without a window or audio hardware. The [capture tests](crates/audio-toolkit-measurement/tests/capture.rs) show how to select a measurement path. The [analysis tests](crates/audio-toolkit-measurement/tests/analysis.rs) show how to reuse the recording after an analysis failure.

CI runs the workspace checks on macOS, Windows and Linux.

```sh
cargo fmt --all -- --check
cargo check --workspace --locked
cargo build --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

Open the [HTML prototype](design/prototypes/workspace.html) directly from disk. Its scripts and fonts are local. The [visual comparison guide](design/visual-tests/README.md) explains how to check the demo layout against the prototype and detect changes against a previous native build.

## License

[All rights reserved](LICENSE). Third-party materials retain their own licenses.
