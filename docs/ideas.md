# Audio Toolkit - Ideas

_Living document for feature ideas, modules, and directions._

**Platform:** Desktop (Rust)
**Focus:** Speaker development & system tuning
**I/O:** Multi-channel input and output

---

## Modes _(tentative arrangement - may restructure)_

1. **Measurement** - Capture and analyze raw acoustic/electrical data.
   - FFT spectrum analysis (single-channel)
   - Transfer function - both continuous live TF and single-sweep capture
   - RTA (real-time analyzer, fractional-octave bands)
   - Impedance measurement (magnitude & phase vs frequency, Thiele-Small extraction)
   - Impulse response capture (swept sine, MLS, pink noise)
   - Coherence display for measurement quality validation
   - Distortion analysis (THD, THD+N, individual harmonics)
   - RT60 (reverberation time)
   - Spectral decay (cumulative spectral decay / waterfall)
   - Step response
   - Turntable measurements - manual mode (prompts user for each angle) and automatic turntable control
   - Spinorama / CEA-2034 (on-axis, listening window, early reflections, sound power, directivity index, estimated in-room response)
   - Directivity plots (polar, balloon, sonogram / directivity heatmap)
   - Spectral reassignment method for increased frequency resolution (configurable time/frequency tradeoff)
   - Advanced delay finder - works across full bandwidth including subwoofers (à la Smaart's sub-alignment tools)
   - Quasi-anechoic measurements - ground-plane capture for LF spliced with time-windowed HF measurement
   - STI / STIPA (speech intelligibility)
   - Loudness metering (LUFS - integrated, short-term, momentary)
   - Multi-mic averaging (combine several measurement mics)
   - Amplifier measurements (output vs distortion, gain linearity, clipping behavior, power compression)

2. **Process** - Post-processing and refinement of captured measurements.
   - **Non-destructive workflow** - processing steps layer on top of the original data as virtual derived measurements; original capture is always preserved. Derived traces stay grouped with their source.
   - Time windowing (gating reflections, quasi-anechoic extraction)
   - Frequency-dependent windowing (longer windows at LF, shorter at HF)
   - Smoothing (fractional-octave, psychoacoustic-weighted)
   - Merge/splice measurements (e.g. nearfield + farfield)
   - Phase unwrapping and minimum-phase derivation
   - Group delay computation
   - Measurement averaging and overlay/comparison

3. **Simulate** - Model and design DSP chains from real data.
   - Filter design on top of measured response (PEQ, high shelf, low shelf, HPF/LPF, FIR)
   - Standard DSP functions: delay, gain, polarity invert, limiter, compressor, routing/matrix
   - Phase-coherent filter design and modeling; FIR filter design (linear-phase, mixed-phase)
   - Target curve optimization - auto-fit EQ to a target curve with configurable max boost limit (cut-only or bounded boost)
   - Crossover network simulation (active multi-way, DSP-based)
   - Predicted summed response with driver offsets and alignment
   - Preset building for individual speakers and full systems
   - Export/apply presets to hardware DSPs (target protocols TBD)

4. **Live** - Real-time system monitoring during performance.
   - Continuous RTA / spectrogram view
   - Transfer function monitoring (virtual soundcheck reference vs live)
   - Level metering (SPL, peak, Leq)
   - IEC 61672 Class 2 compliant measurements
   - A, C, and Z (flat) frequency weighting curves
   - Fast, Slow, and Leq time-weighted averaging
   - Alert thresholds (feedback detection, limit warnings)

---

## Ideas

### System Layout View
- Top-down plan of the venue/system - place speakers, define arrays, set angles and splay.
- **Interactive sound distribution modeling** - adjust speaker positions/angles and see predicted coverage update in real time.
- **Coverage / interference heat map** - visualize constructive and destructive interference patterns across the listening plane; frequency-dependent coverage mapping.
- **Reflection analysis** - first-arrival identification, early/late reflection paths on the plan.
- **Mic position from delay** - determine measurement mic location by measuring delay from L and R mains (trilateration). Option to choose which speaker is the delay reference for TF and other dual-channel measurements.
- **Measurement point sequencing** - define a series of mic positions on the plan; the app walks you through them in order, collecting and tagging data per position.

### Automated DSP Measurement
- When a DSP integration is active, support a "measure all ways" workflow: the software iterates through each output on the DSP, muting everything except the output currently being measured, captures data, then moves to the next - fully automated.

### DSP Integration
- Mixing Station-style approach: one unified interface supporting many DSP platforms (protocol abstraction layer).
- Read/write DSP parameters (EQ, delay, gain, mute, routing).
- Ties into Simulate (push presets) and Automated Measurement (mute control).

### Session / Project Management
- Save and reload entire measurement sessions - all captures, processing chains, simulation state, layout view, and DSP config.
- Undo / redo across all actions.

### Scripting / Automation API _(needs scoping)_
- Potential for user-defined measurement sequences, custom processing chains, turntable automation, and DSP batch operations.
- TBD: embedded scripting language vs external API vs both.

### Import / Export
- **Chart export** - export any chart/plot as image (PNG, SVG, etc.).
- **Data import** - read FR, impedance, phase data from other tools (REW, ARTA, Smaart, KLIPPEL, etc.); support common text/CSV formats.
- **Data export** - write measurement data in interoperable formats so results can be shared or opened elsewhere.

### Calibration & Hardware
- Microphone calibration file support (.cal / .txt)
- Soundcard / interface calibration via loopback (latency compensation, frequency/phase correction)
- Audio backend support: ASIO, CoreAudio, JACK; stretch goal: network audio (Dante / AES67)

---

## Future / Out of Scope (for now)

- Enclosure modeling (sealed, ported, bandpass from T/S parameters)
- All-pass filter modeling for driver alignment
- Analog / passive crossover simulation
