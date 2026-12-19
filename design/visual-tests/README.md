# Compare the HTML reference with the native workspace

Run from this directory on a Mac with Metal, Rust 1.100 or newer, Node 20 or newer and pnpm 12. The first run builds the Rust example. All captures use local files and simulated data.

```sh
pnpm install --frozen-lockfile
pnpm exec playwright install chromium
pnpm run visual
```

To use an installed Chromium instead, skip the browser install and set `CHROMIUM_PATH` to the executable. Use the same browser build and platform when comparing runs.

## Review a change

Each size in [the output directory](../../target/visual-tests/) contains the following files at 2× scale.

| File | Contents |
| --- | --- |
| `reference.png` and `native.png` | HTML reference and native GPUI workspace |
| `overlay.png` | Equal blend at the original coordinates |
| `diff.png` | Exact matches in black, small changes in red and larger changes approaching white |
| `magnitude-diff.png`, `magnitude-overlay.png`, etc. | Crops at the HTML pane boundaries so misplaced panes stay visible |
| `reference.json` | Browser version, logical bounds, computed styles, plot landmarks, sampled traces and readings at 1,600 Hz |
| `native.json` | Logical bounds reported by the native app |
| `report.json` | Changed pixel counts, maximum channel differences and signed edge offsets in physical pixels where both sides report bounds |

Start at 1440 × 900. Check the compact layouts at 1100 × 700 and 1100 × 640. Both versions fold spectrograph history at the shortest height. The prototype clock stops before the first simulation tick. The native example opens Compare with the same two traces and cursor pinned at 1,600 Hz.

```sh
pnpm test
pnpm run reference
pnpm run compare --check-geometry
pnpm run compare --region titlebar
```

The test captures the HTML workspace twice in independent browser contexts, then shifts a grip by one physical pixel and checks that the difference stays inside Magnitude. Run `reference` when the prototype changes. Run `compare` repeatedly while editing Rust. It reuses the saved HTML reference and captures the native app again. Omit `--region` to regenerate all pane crops. The region names come from `reference.json`.

Use `--check-geometry` to fail on missing bounds or any rounded edge more than one physical pixel from the HTML reference. This covers the title bar, workspace, footer and eight pane frames. Combine it with `--region` to check a single frame. Review text, plot lines and spectrograph texture separately in the images.

The [capture example](../../crates/audio-toolkit-demo/examples/capture_workspace.rs) renders the same root view as the demo. It requires access to a Metal device even when running headlessly. The offscreen title bar omits the space reserved for macOS window controls. Check those controls and window dragging in the desktop app.

## Check a native baseline

By default, differences from the HTML reference are informational. Use `--check` to fail on any changed pixel in the chosen region or across the whole window. Dimension mismatches always fail. Text and line antialiasing can differ across renderers, so use a reviewed native render for exact regression checks.

After reviewing all three native renders, save them outside the output directory. For example, from this directory in a POSIX shell, run

```sh
baseline=$(mktemp -d)
for size in 1440x900 1100x700 1100x640; do
  mkdir "$baseline/$size"
  cp "../../target/visual-tests/$size/native.png" "$baseline/$size/"
done
pnpm run compare --baseline "$baseline"
```

This checks fresh native renders against the saved PNGs and exits with a failure if pixels changed. It still uses the HTML region coordinates. Keep the same reference for region checks. Generated files under `target` are disposable.
