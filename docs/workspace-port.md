# Native workspace and visual reference

## Native workspace

Measurement and the comparison demo share the same layout controls. Use a tile’s **…** menu to maximize, duplicate or close it. Double-click the grip or header to maximize or restore a tile. Use **Undo** to reopen a tile you just closed. Click **+** to copy the layout and double-click a tab to rename it. Names and layouts last until you quit.

### Measurement

Run `cargo run` from the repository root. Measurement opens with a Capture tile and empty Magnitude and Impulse plots. Choose **No project → New project…** to name the project.

1. Choose **Capture sweep** or press **C** to run a five-second logarithmic sweep through fake audio. The default filtered return adds 10 ms of delay.
2. Watch progress in the center of the status bar. To cancel during capture, choose **Stop sweep** or press **Esc**. You can also click **Esc Stop sweep** on the left of the status bar, even when the Capture tile is hidden.
3. When analysis finishes, inspect both traces together. Click the Magnitude plot to unpin the cursor, move across the trace to inspect it and click again to pin it. Choose a time range in the Impulse header to zoom. **Full** shows the full recorded tail. When no sweep is running, press **Esc** to restore a maximized tile.

Each completed [recording](../GLOSSARY.md#capturing-measurements) stays in memory until the project closes, even if analysis fails.

To try a truncated capture, set **Tail** to 5 ms and run another sweep. The delay exceeds the tail, so the end of the return is missing. Zooming cannot recover those samples. Increase **Tail** to the default 500 ms and choose **Capture sweep** again.

### Comparison demo

Run `cargo run -p audio-toolkit-demo` to open the native Compare workspace. The [HTML workspace](../design/prototypes/workspace.html) is the visual reference. The [docking prototype](../design/prototypes/docking.html) shows the current tile interactions. The native app uses the same Atkinson Hyperlegible fonts, Volt artwork and Iris theme.

Compare opens with the cursor pinned at 1,600 Hz. Select A in Project and Shift-click another row for B. Check the tree badges, legend, cursor dots and Inspector together. Select B as A to swap the pair and reverse the sign of the difference. Resize the window to check the pinned frequency.

Choose a view from a tile’s name. Several tiles can show the same view. Each keeps its own magnitude range, phase wrap, coherence override, RTA banding and impulse zoom. The cursor, trace selection, spectrograph history and live controls are shared.

- Drag a grip to move a tile or hold Alt while dragging to copy it. Use the outer rails to dock along a workspace edge, the rails on dividers to insert a row or column, and the compass to split just the hovered tile. Escape cancels a drag.
- Right-click a header to open the tile menu. If you close the last tile, choose a view to start again.
- Drag a divider to resize only the panes along that edge. The divider stops when a neighboring pane reaches its minimum size. Double-click to reset its position as far as the neighboring panes allow. **Undo** (Cmd/Ctrl+Z) reverses one change in the active tab. Each change to magnitude range, coherence overlay, phase wrap, RTA banding or impulse zoom has its own step. For example, after moving a tile and changing its range, undo once to restore the range and again to reverse the move. **Reset** restores the tab’s initial layout.

Use the title bar to switch among Compare, Transfer, Impulse and Spectrum. Each layout remembers its panes, divider positions and focus. A/B selection and the pinned cursor follow you across tabs. In Spectrum, change the RTA banding or scrub history to compare the spectrum line with the selected spectrograph row.

Double-click the project name to edit it in place. Press Enter or click away to save a name, or Escape to cancel. Cancelling a new copy discards it. **Reset layout** restores a copy to the arrangement it had when created. **Remove layout** in the project menu is available for copies only.

#### Try the simulated controls

The app runs on [simulated responses](../crates/audio-toolkit-demo/src/demo.rs) and a looping minute of spectrograph history. No audio device is opened. The generator produces no sound. Device details, levels, alignment and captures are for exercising the UI.

- In Live, use **Space** with the workspace focused to pause or resume. Turn pink noise off to hold the plots. Turning it back on ramps the meters up over one second. The output level is limited to −6 dBFS.
- In Transfer, change the input, averaging and smoothing. Click the reference delay to type a value or drag sideways anywhere on the joined control. Each pixel adjusts the delay by 0.01 ms. **Escape** cancels a drag. **Find & align** uses the simulated input's arrival time.
- Press **C** or choose **Capture live** in Transfer or the Project menu. The demo selects the new row under **Measurements → Captured measurements**. Each take keeps its input, delay and simulated response until you quit. Averaging and smoothing apply to all takes. Capturing plays and records no audio and writes no project file.
- Right-click a trace in Project to choose A or B, solo the row or toggle visibility. In a dropdown use the arrow keys to highlight an option, Enter to accept or Escape to cancel.
- Choose an impulse time range in the pane header. Ref zoom aligns each peak to its reference delay. Fixed ranges show absolute time and expand to include the selected peaks. Drag the window edges or use Left and Right when focused. The visual window leaves the frequency response ungated.

## Where to make changes

| Area | Rust | HTML reference |
| --- | --- | --- |
| Project name, layout tabs and commands | [Workspace](../crates/audio-toolkit-shell/src/workspace.rs), [title bar](../crates/audio-toolkit-shell/src/workspace_bar.rs) and [key bindings](../crates/audio-toolkit-demo/src/shortcuts.rs) | [Title bar](../design/prototypes/titlebar.js) |
| Pane placement, divider positions and compact layouts | [Presets](../crates/audio-toolkit-demo/src/layout/presets.rs), [layout](../crates/audio-toolkit-tiling/src/layout.rs), [dividers](../crates/audio-toolkit-tiling/src/divider.rs) and [pane frame](../crates/audio-toolkit-tiling/src/frame.rs) | [Layout](../design/prototypes/layout.js) |
| Tile actions and drop targets | [Actions](../crates/audio-toolkit-tiling/src/tile_menu.rs), [popup menu](../crates/audio-toolkit-ui/src/popup_menu.rs), [targets](../crates/audio-toolkit-tiling/src/layout/docking.rs) and [overlay](../crates/audio-toolkit-tiling/src/dock_overlay.rs) | [Docking](../design/prototypes/docking.js) |
| A/B selection, visible traces and cursor readings | [Comparison](../crates/audio-toolkit-demo/src/comparison.rs) and [selection](../crates/audio-toolkit-demo/src/comparison/selection.rs) | [Comparison](../design/prototypes/compare.js) |
| Simulated data and presentation | [Demo](../crates/audio-toolkit-demo/src/demo.rs) and [plot adapters](../crates/audio-toolkit-demo/src/plots.rs) | [Demo](../design/prototypes/demo.js) |
| Frequency axis, grid, response curves and edge fades | [Frequency plots](../crates/audio-toolkit-plots/src/lib.rs) | [Plot drawing](../design/prototypes/plots.js) |
| Impulse overlay and draggable time window | [Impulse plot](../crates/audio-toolkit-plots/src/impulse.rs) | [Impulse](../design/prototypes/impulse.js) |
| Live and Transfer | [Panels](../crates/audio-toolkit-demo/src/controls.rs) and [reusable controls](../crates/audio-toolkit-ui/src/lib.rs) | [Controls](../design/prototypes/controls.js) |
| Spectrograph timeline | [History](../crates/audio-toolkit-demo/src/history.rs) | [History](../design/prototypes/history.js) |

Each tab owns a [tiling state](../crates/audio-toolkit-tiling/src/tiling.rs) with tile positions, plot settings, focus and its own undo history. The [demo](../crates/audio-toolkit-demo/src/app.rs) supplies the [pane content](../crates/audio-toolkit-demo/src/pane.rs) and [header controls](../crates/audio-toolkit-demo/src/header.rs). Every layout reads the same comparison. The demo supplies samples and display options to the plotting library. The library owns axis projection, drawing and the visual impulse window. The project tree and Inspector read the same A/B selection as the plots.

The HTML reference and Rust demo use the same seeded responses. One demo take supplies the magnitude, phase and impulse traces. It contains no audio samples.

The [demo palette](../crates/audio-toolkit-demo/src/comparison/colors/palette.rs) maps each angle’s position in the sweep to a narrow OKLCH hue range around the theme accent. Lightness decreases as the angle increases. Listening positions and saved takes use the same contrast and lightness limits. They aim for the largest OKLab distance from existing traces, giving visible traces priority when saving a take. Each take keeps its assigned color. Full-opacity colors have at least 6:1 contrast against the plot background. As more takes accumulate, colors can get closer together. Use the Inspector’s A/B labels and trace names to confirm the pair.

## Visual checks

The [capture example](../crates/audio-toolkit-demo/examples/capture_workspace.rs) uses a frozen first frame without OS window controls. Attaching a layout observer to a normal window only reports bounds. It leaves the clock and native control spacing alone.

To generate the 1100 × 700 Compare screenshot locally, run this from the repository root on a Mac with Metal.

```sh
cargo run --locked -p audio-toolkit-demo --example capture_workspace -- 1100 700 target/workspace.png
```

Follow the [visual comparison guide](../design/visual-tests/README.md) for the three reference sizes. Check geometry against the HTML reference. Check exact pixels against a previous native render at the same scale on the same platform. Test OS window controls and window dragging separately in the desktop app.
