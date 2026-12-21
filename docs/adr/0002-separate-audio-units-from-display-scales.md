# Separate audio unit conversions from display scales

The same −20 dBFS reading sits halfway along the demo's level meter and two thirds along its generator slider. Converting a quantity to dBFS and deciding where to draw it are independent operations.

Add audio quantities and conversions to the GPUI-independent `audio-toolkit-units` as features need them. Generic controls in `audio-toolkit-ui` accept a scale that maps values to normalized positions and back, so drawing and pointer input agree even on nonlinear scales.

`audio-toolkit-audio-ui` composes those controls into meters, gain and delay controls, readouts and trace legends. It supplies audio-specific scales, formatting and reusable color calculations. Applications decide which traces receive which colors. `audio-toolkit-plots` keeps responsibility for drawing and interacting with plots.

Introduce the units and audio UI crates with the first real level meter. Acquisition supplies sample peaks and a separate full-scale flag for each input. Check the original sample before conversion to `f32` because rounding can change whether it appears to reach full scale. A meter may hold a peak or let the user acknowledge its indicator. The full-scale warning stays with the recording after acknowledgment.
