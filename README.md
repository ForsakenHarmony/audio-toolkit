# Audio Toolkit

Audio Toolkit is a Rust desktop workspace for loudspeaker development and system tuning. The current build uses simulated measurements. It opens no audio devices, produces no sound and keeps changes in memory until you quit.

## Run

Use Rust 1.100 or newer. From the repository root, run `cargo run -p audio-toolkit`.

Click a project row to select A and Shift-click another to select B. Drag the pane grips to rearrange the workspace. Press Space to pause the simulation or C to capture a comparison trace. The [workspace guide](docs/workspace-port.md) covers the other controls.

## Desktop theme

[theme.toml](crates/audio-toolkit-ui/theme.toml) defines the built-in colors, typography, corner radii and opacity for controls, panes and plots. To try changes without rebuilding, save just the settings you want to override in a separate file such as `my-theme.toml`.

```toml
[colors]
accent = 0x66e0ad

[font]
body = 12.0
plot = 11.0
```

Run `AUDIO_TOOLKIT_THEME=./my-theme.toml cargo run -p audio-toolkit`. Restart the app to pick up edits. Unspecified settings keep their defaults. If the file is unreadable or invalid, the app logs the error and uses the entire built-in theme.

Font sizes and line heights use logical pixels. The desktop layout has fixed row heights, so very large type may clip.

## Workspace

| Crate | Responsibility |
| --- | --- |
| [audio-toolkit](crates/audio-toolkit/src/main.rs) | Starts the platform application and hands control to the GUI. |
| [audio-toolkit-gui](crates/audio-toolkit-gui/src/lib.rs) | Owns windows, commands, layout, comparison state and demo data. |
| [audio-toolkit-plots](crates/audio-toolkit-plots/src/lib.rs) | Renders frequency and impulse plots from caller-supplied samples. |
| [audio-toolkit-ui](crates/audio-toolkit-ui/src/lib.rs) | Provides controls, the palette and fonts on top of GPUI Fast and GPUI Base. |

The GUI depends on both libraries. Plots use shared UI styles and controls. Neither library depends on the GUI or the executable.

## Verify

```sh
cargo fmt --all -- --check
cargo check --workspace --locked
cargo build --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

Open the [HTML prototype](design/prototypes/workspace.html) directly from disk. Its scripts and fonts are local. The [visual comparison guide](design/visual-tests/README.md) explains how to check the native layout against the prototype and detect changes against a previous native build.
