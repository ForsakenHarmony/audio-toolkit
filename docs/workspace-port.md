# Native workspace and visual reference

## Native workspace

### Shared layout controls

Measurement and the comparison demo share these controls. Names and layouts last until you close the window. Use the project menu for layout commands. On macOS, **Edit → Undo**, **Edit → Redo** and **View → Reset Layout** act on the current layout. While you edit a name or delay, Undo and Redo apply to that field until you finish editing.

Open **Settings** with the gear, **⌘,** on macOS or **Ctrl+,** on Windows and Linux. On macOS you can also choose **Audio Toolkit → Settings…**. The device name still opens **Audio setup** directly.

- Click **+** to copy the current layout. Press **Esc** while naming the new copy to discard it. Double-click a tab or the project name to rename it. Press Enter or click away to save, or **Esc** to cancel.
- Choose a view from a tile’s name. Several tiles can show the same view. Open **…** or right-click the header to maximize, duplicate or close a tile. Double-click the grip or header to maximize or restore it. If you close the last tile, choose a view to start again.
- Drag a grip to move a tile or hold Alt while dragging to copy it. Use the outer rails to dock along a workspace edge, the rails on dividers to insert a row or column, and the compass to split just the hovered tile. **Esc** cancels a drag.
- When a tile has more rows than fit, hover over it to widen the thin scrollbar on the right. Drag the thumb to scroll.
- Drag a divider to resize the panes along that edge. It stops when a neighboring pane reaches its minimum size. Double-click to reset its position as far as the neighboring panes allow.
- **Undo** (Cmd/Ctrl+Z) reverses one change in the active tab, including closing a tile. **Redo** (Shift+Cmd+Z on macOS or Ctrl+Y on Windows and Linux) reapplies it. After moving a tile and changing its magnitude range, undo once to restore the range and again to reverse the move.
- **Reset layout** restores the active tab’s initial layout. For a copy, that’s the arrangement it had when created. The project menu offers **Remove layout** only for copies.

### Measurement

Run `cargo run` from the repository root. Measurement opens with **Project** and **Inspector** on the left, empty Magnitude and Impulse plots in the center and **Capture** on the right. Choose **Untitled 1 → New project…** to name the current project.

To work on a separate project, choose **New window** in the project menu or press **Cmd+N** on macOS or **Ctrl+N** on Windows and Linux. On macOS you can also choose **File → New Window**. Each window starts with an empty, numbered project. **Cmd+W** on macOS or **Ctrl+W** on Windows and Linux closes the current window and discards its unsaved work. Closing the last window quits the app.

Only one project can run a sweep at a time, including with fake audio. You can inspect earlier recordings in other windows while a sweep runs. Their status bars name the project using audio, even when the Capture tile is hidden.

Click the device name in **Capture** or the title bar to open [Audio setup](audio-devices.md). Choose the host, devices and project rate there, then select the input and output channels in **Capture**. These settings apply across layouts. Keep **Fake audio** selected to try a sweep without playing sound. On Linux, check the [experimental PipeWire route](audio-devices.md#native-pipewire-on-linux) before enabling playback.

1. Check the playback peak, then choose **Capture sweep** to run a five-second logarithmic sweep. With **Fake audio**, you can also press **C**. The simulated filtered return adds 10 ms of delay.
2. Watch progress in the center of the status bar. To cancel during capture, choose **Stop sweep** or press **Esc**. You can also click **Esc Stop sweep** on the left of the status bar, even when the Capture tile is hidden.
3. When analysis finishes, inspect both traces together. Click the Magnitude plot to unpin the cursor, move across the trace to inspect it and click again to pin it. Choose a time range in the Impulse header to zoom. **Full** shows the full recorded tail. When no sweep is running, press **Esc** to restore a maximized tile.

Each completed [recording](../GLOSSARY.md#capturing-measurements) gets a row under **Project → Measurements** and stays in memory until the project closes. Select a sweep to see its traces and inspect its recording settings, channel roles and warnings in **Inspector**. Its color matches the plot legends and traces and stays the same through retries.

Click **Measurements** or use Left and Right in the tree to collapse and expand the group. Collapsing keeps the selected sweep on screen. Completing another capture reopens the group and selects the new sweep.

Changing the project rate affects future sweeps. Earlier recordings keep their samples and show a rate beside their name only when it differs from the project rate. In a narrow **Project** tile, **Sweep 1** appears as **#1**. Hover over the purple dot to see the differing rate.

If analysis fails, select the sweep in **Project**. Click its miniature waveform to view the recorded input and duration. The waveform is scaled to its own peak. Check **Recording** in **Inspector** for possible input clipping and **Analysis** for the failure reason.

**Retry analysis** appears beside the waveform only when another attempt can help. If **Project** is hidden or **Measurements** is collapsed, the action moves to the status bar. It reuses the same samples without playing audio. You can select another sweep while analysis runs. The result stays with the original row.

To try a truncated capture with **Fake audio**, set **Tail** to 5 ms and run another sweep. The delay exceeds the tail, so the end of the return is missing. **Retry analysis** is unavailable for a **Short tail** recording because only a new sweep can record those samples. Increase **Tail** to the default 500 ms and choose **Capture sweep** again. The new sweep gets its own row alongside the original.

#### Export a frequency response

Select one analyzed sweep in **Project**. Right-click it or press **Shift+F10** and choose **Export FRD…**. You can also choose **Export selected FRD…** in the project menu, even with the Project tile closed. Choose a destination and keep the `.frd` extension. The suggested name `Sweep.frd` leaves out the sweep number because VituixCAD can read numbers in filenames as measurement angles.

If the file already exists, check the full path before choosing **Replace**. Audio Toolkit asks for confirmation even if the system save dialog already asked. A file can appear after that dialog closes, and on macOS a repeated extension such as `Woofer.frd.frd` can become `Woofer.frd`.

Only one project can export at a time. Once you confirm the destination, the save finishes even if you close the project window. If a save fails, dismiss the error before exporting again. During a sweep, replacement and error dialogs in that window wait until capture ends so you can still press **Esc** or click **Stop**.

The [FRD file](sweep-analysis.md#frd-export) contains relative gain and phase across the swept band. The generated sweep sets time zero, so the phase includes device and path delay. The gain has no SPL calibration.

### Comparison demo

Run `cargo run -p audio-toolkit-demo` to open the native Compare workspace. The [HTML workspace](../design/prototypes/workspace.html) is the visual reference. The [docking prototype](../design/prototypes/docking.html) shows the current tile interactions. The native app uses the same Atkinson Hyperlegible fonts and Iris theme.

Compare opens with the cursor pinned at 1,600 Hz. Select A in Project and Shift-click another row for B. Check the tree badges, legend, cursor dots and Inspector together. Select B as A to swap the pair and reverse the sign of the difference. Resize the window to check the pinned frequency.

Each tile keeps its own magnitude range, phase wrap, coherence override, RTA banding and impulse zoom. Each change to these settings has its own undo step. The cursor, trace selection, spectrograph history and live controls are shared.

Use the title bar to switch among Compare, Transfer, Impulse and Spectrum. Each layout remembers its panes, divider positions and focus. A/B selection and the pinned cursor follow you across tabs. In Spectrum, change the RTA banding or scrub history to compare the spectrum line with the selected spectrograph row.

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

The [shared palette](../crates/audio-toolkit-theme/src/palette.rs) maps each angle’s position in the sweep to a narrow OKLCH hue range around the theme accent. Lightness decreases as the angle increases. Listening positions and saved takes use the same contrast and lightness limits. They aim for the largest OKLab distance from existing traces, giving visible traces priority when saving a take. Each take keeps its assigned color. Full-opacity colors have at least 6:1 contrast against the plot background. As more takes accumulate, colors can get closer together. Use the Inspector’s A/B labels and trace names to confirm the pair.

## Visual checks

The [capture example](../crates/audio-toolkit-demo/examples/capture_workspace.rs) uses a frozen first frame without OS window controls. Attaching a layout observer to a normal window only reports bounds. It leaves the clock and native control spacing alone.

To generate the 1100 × 700 Compare screenshot locally, run this from the repository root on a Mac with Metal.

```sh
cargo run --locked -p audio-toolkit-demo --example capture_workspace -- 1100 700 target/workspace.png
```

Follow the [visual comparison guide](../design/visual-tests/README.md) for the three reference sizes. Check geometry against the HTML reference. Check exact pixels against a previous native render at the same scale on the same platform. Test OS window controls and window dragging separately in the desktop app.
