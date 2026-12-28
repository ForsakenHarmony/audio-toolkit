# Audio Toolkit

Audio Toolkit is a Rust desktop workspace for loudspeaker development and system tuning. The Measurement workspace starts empty. Startup is silent. Linux users can opt into experimental PipeWire sweep capture.

## Run

Use Rust 1.100 or newer. Linux builds of the desktop app and CPAL backend need ALSA, PipeWire 0.3.53 or newer, pkg-config and libclang. On Debian or Ubuntu install `libasound2-dev libpipewire-0.3-dev pkg-config libclang-dev`. See [Linux audio setup](docs/audio-devices.md#native-pipewire-on-linux) for runtime requirements and capture limitations.

Run `cargo run` from the repository root to open Measurement. Follow the [Measurement guide](docs/workspace-port.md#measurement) to capture a sweep with fake audio and inspect its magnitude and impulse response. To play and record a sweep on an audio interface, select a compatible route in [Audio setup](docs/audio-devices.md) and **Capture**.

Run `cargo run -p audio-toolkit-demo` to explore the simulated comparison workspace. Changes last until you quit.

See the [comparison demo guide](docs/workspace-port.md#comparison-demo) for controls and shortcuts and the [glossary](GLOSSARY.md) for measurement terms.

Run `cargo run -p audio-toolkit-ui --example gallery` to open the component gallery. The standard and compact forms share values so you can compare their spacing with the same content.

## Desktop theme

[The shared Rust theme](crates/audio-toolkit-theme/src/lib.rs) defines colors, typography, corner radii and opacity for controls, panes and plots. Edit `THEME` and rebuild to change the appearance. Sizes use logical pixels.

## Workspace

| Crate | Responsibility |
| --- | --- |
| [audio-toolkit](crates/audio-toolkit/src/main.rs) | Starts the platform application and hands control to the GUI. |
| [audio-toolkit-gui](crates/audio-toolkit-gui/src/lib.rs) | Opens the Measurement workspace. |
| [audio-toolkit-measurement](crates/audio-toolkit-measurement/src/lib.rs) | Coordinates sweep capture, stores recordings and provides deterministic fake audio. |
| [audio-toolkit-cpal](crates/audio-toolkit-cpal/src/lib.rs) | Discovers devices, checks routes and runs CPAL streams. |
| [audio-toolkit-analysis](crates/audio-toolkit-analysis/src/lib.rs) | Computes impulse and transfer functions from recordings. |
| [audio-toolkit-project](crates/audio-toolkit-project/src/lib.rs) | Keeps recordings, measurements and direct source links independent of the window and audio devices. |
| [audio-toolkit-units](crates/audio-toolkit-units/src/lib.rs) | Measures sample peaks and converts them to dBFS without GPUI. |
| [audio-toolkit-audio-ui](crates/audio-toolkit-audio-ui/src/lib.rs) | Draws level meters and handles Clip acknowledgment. |
| [audio-toolkit-demo](crates/audio-toolkit-demo/src/lib.rs) | Supplies layout presets, pane content, comparison commands and simulated data. |
| [audio-toolkit-shell](crates/audio-toolkit-shell/src/lib.rs) | Manages layout tabs and provides native window integration, the project menu and the footer. |
| [audio-toolkit-plots](crates/audio-toolkit-plots/src/lib.rs) | Renders frequency and impulse plots from caller-supplied samples. |
| [audio-toolkit-tiling](crates/audio-toolkit-tiling/src/lib.rs) | Arranges panes and handles docking, resizing, tile actions and undo within each layout. |
| [audio-toolkit-theme](crates/audio-toolkit-theme/src/lib.rs) | Supplies the static theme and bundled fonts. |
| [audio-toolkit-ui](crates/audio-toolkit-ui/src/lib.rs) | Provides controls on top of GPUI Fast and GPUI Base. |

The demo supplies pane types, settings and presets to the tiling library. Tiling and plots use the shared theme. Tiling also uses UI controls. The libraries are independent of the GUI and executable.

## Headless capture

Fake capture and offline analysis build without GPUI, CPAL or system audio development packages. Run `cargo run -p audio-toolkit-analysis --example headless` to send a sweep through a simulated cable. The [example](crates/audio-toolkit-analysis/examples/headless.rs) recovers a 1 ms delay and a gain of 0.5.

A caller can run `SweepCapture::run` inline or on its own worker. A GUI or remote command handler can hold a clone of `CaptureControl` for that run, read `progress()` at its own pace and request `stop()`. Stop takes effect at block boundaries, including the one after the final block. Once the coordinator enters `Progress::Finishing`, Stop leaves the recording intact. The caller owns threading, command delivery and storage.

Use `CaptureControl::snapshot()` to read progress and the latest complete block’s playback and input peaks together. Each input’s `full_scale_blocks` counts blocks that reached full scale during this sweep. A slow reader can detect a hit even after the level falls. Acknowledging the meter leaves the recording’s warning intact.

The duplex backend exchanges interleaved audio blocks. `SweepRecording` keeps the selected inputs in order and groups the output channel, stimulus settings and exact generated samples in `SweepPlayback`.

Each `RecordedInput` retains a `reached_full_scale` flag. The backend checks both integer endpoints or a finite floating-point magnitude of at least one before converting to `f32`. This matters because `i16::MAX` converts to slightly below one, while `i32::MAX - 1` rounds to one.

To analyze existing samples without a backend, pass the device configuration, stream metadata, exact playback and recorded inputs to [`SweepRecording::from_samples`](crates/audio-toolkit-measurement/src/recording.rs). It checks sample rates, channel selection and frame counts. Wrap the recording in an `Arc` and keep it for [analysis retries](crates/audio-toolkit-analysis/tests/offline.rs).

[ProjectData](crates/audio-toolkit-project/src/lib.rs) assigns separate IDs to recordings and measurements within each project. Add the recording as soon as capture finishes. Each sweep analysis keeps its settings, version and outcome under its own measurement ID. [Two measurements can use different inputs of the same recording](crates/audio-toolkit-project/tests/sources.rs). Renaming, reordering and retrying either one leaves the samples intact.

`SweepAnalysis` selects the response by device channel index. Use `measurement.channel(ChannelRole::Measurement)` to identify that input and `measurement.channel(ChannelRole::Reference)` to identify the output that carried the generated sweep. Timing and level are uncalibrated.

Read magnitude and phase from `measurement.transfer_function()`. Each point retains the complex ratio where defined and flags weak excitation. The impulse is a separate band-limited trace for inspecting arrivals. See [sweep analysis](docs/sweep-analysis.md) for the usable band, impulse scale and noise tolerances.

The [audio workflow table](docs/adr/0005-separate-input-collection-from-playback.md#audio-workflows) shows how inputs, playback and references fit together for sweeps and planned live measurements.

Capture rejects a tail shorter than the minimum round-trip delay reported by the backend. Hardware and acoustic delays can exceed that minimum. A successful capture alone cannot establish that the full response fits in the tail.

## Worktree setup

Run [`./scripts/warm-cargo-cache.sh`](scripts/warm-cargo-cache.sh) from any worktree to prepare the primary checkout for new worktrees. The shell script builds and checks the clean primary checkout, compiles tests, runs Clippy and renders screenshots. Concurrent runs share a lock via `lockf` on macOS or `flock` on Linux. Use `--skip-screenshots` on machines without a compatible GPU.

After merges, run `./scripts/warm-cargo-cache.sh --update` to fetch and fast-forward to `origin/main` first. This works on Git `main` or with an empty, undescribed working change in a colocated jj checkout. Without `--update`, the script uses the current primary revision.

If the primary revision predates the capture script, the warmer finishes the Cargo build and leaves any existing screenshot baseline untouched. Run `./scripts/capture-screenshots.sh` in the linked worktree to capture its own UI.

### Pruning the build cache

After the build and any screenshot captures succeed, the warmer uses [cargo-autoprune](https://github.com/s00d/cargo-autoprune) to remove stale artifacts from the primary checkout's `target/debug/`. It leaves release builds and other worktrees alone. If the remaining cache exceeds 10 GiB, the oldest build units go first. Set the budget with `--max-debug-gib N`. The build can temporarily exceed this budget.

Install the extension once with `cargo install --locked cargo-autoprune`. If it is missing from `PATH`, the script skips cleanup. Preview removals without fetching or building the workspace with `./scripts/warm-cargo-cache.sh --dry-run`.

### UI comparisons

The [capture script](scripts/capture-screenshots.sh) runs each workspace's own example to render empty Measurement and the frozen demo at the default and minimum window sizes. The warmer keeps one set in the shared Git directory, outside the `target/` copied into new worktrees. It reuses complete captures for the same commit.

For a PR against `main`, check that the cached revision matches the PR's merge base before pairing the images. If it differs, the comparison may include unrelated changes from `main`.

```sh
before="$(git rev-parse --path-format=absolute --git-common-dir)/audio-toolkit-screenshots"
test "$(cat "$before/revision")" = "$(git merge-base HEAD origin/main)" &&
    ./scripts/capture-screenshots.sh target/after
```

Attach changed pairs from `$before` and `target/after` to the PR description. Keep the PNGs local until upload.

## Verify

Run `cargo test -p audio-toolkit-measurement -p audio-toolkit-analysis -p audio-toolkit-project` to exercise the sweep without a window or audio hardware. The [capture tests](crates/audio-toolkit-measurement/tests/capture.rs) show how to select a measurement path. The [analysis tests](crates/audio-toolkit-analysis/tests/analysis.rs) show how to reuse the recording after an analysis failure.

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
