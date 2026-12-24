# Share desktop components with the simulated workspace

Open an empty Measurement workspace by default. Keep the simulated workspace runnable as a component showcase in `audio-toolkit-demo` so we can exercise the same controls and plots as the application without audio hardware. The demo keeps its simulated workflows and follows changes to shared components, even when that means updating its visual baselines.

Both applications compose views and own their workflows, commands and layout choices. Shared components own their appearance, interaction and accessibility. A Cargo gallery example lets us review individual component states that are hard to reproduce in the demo.

Extract the existing static theme and bundled fonts into `audio-toolkit-theme` so rendering crates can share them without importing unrelated controls. Defer runtime theme switching and configurable density.

`audio-toolkit-shell` owns native window integration, standard window actions and the title bar and footer containers. Each application supplies its own content and commands so the measurement workflow can evolve independently of the demo's comparison workspace.

`audio-toolkit-tiling` owns the conversion from window coordinates to pane coordinates and the space reserved for tile headers. A pane chooses whether its content starts below the header or extends underneath it. Plots map the pointer to a frequency using their own laid-out bounds. At fractional display scales, GPUI can snap the plot edges to slightly different positions than the pane layout predicts.
