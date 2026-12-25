# Sweep analysis

The generated sweep is the reference. Delay includes device and buffering latency.
The magnitude trace covers 20 Hz through the lower of 20 kHz and 45% of the
sample rate. Use 100 Hz to 10 kHz for the noisy-path accuracy figures below.
Treat 20–100 Hz and 10 kHz to the upper limit as estimates outside those
tolerances. In the 48 kHz example below, RMS error rose from 0.0535 dB in
the tested interior to 1.18 dB in the final 500 Hz.

## Measured transfer function

Analysis reads the recorded input and generated sweep as `f32` and widens
each sample directly into a zero-padded `Complex64` FFT buffer. The transforms,
transfer function and derived impulse retain double precision. This limits
rounding during analysis but cannot recover detail lost during capture.

`Measurement::transfer_function()` retains the complex ratio `Y / X` at each
positive frequency in the swept band. Y is the recorded spectrum and X is
the generated playback spectrum. Both transforms include the same lead-in
and padding. Use this ratio for processing, magnitude and phase.

| Stimulus at this frequency | Stored estimate | Magnitude and phase |
| --- | --- | --- |
| At least −50 dB relative to the strongest playback bin | `Measured` with the raw ratio | `magnitude_db()` and `phase_radians()` |
| Below −50 dB but nonzero | `WeakExcitation` with the raw ratio | Both return `None` |
| Zero | `NoExcitation` | Both return `None` |

Draw a gap for missing values. A measured zero response has magnitude −∞ dB
and undefined phase. The phase angle ranges from −π to π radians and
includes the uncalibrated path delay.
Excitation describes playback only. A disconnected input can still give a
noisy ratio even when playback is strong.

The weakest in-band playback bins measured −36.3 to −36.4 dB across the
four tested rates. All passed the excitation threshold. No denominator
floor, taper or peak normalization changes the stored ratio.

## FRD export

The exporter uses the original frequency grid of the [measured transfer function](#measured-transfer-function).
Plot zoom, visibility, smoothing, display units and phase wrapping settings have no effect.
Each UTF-8 line ends with LF. Lines starting with `*` identify the measurement,
timing reference and units. Data rows contain three tab-separated values with
a decimal point and six digits after it.

| Column | Value |
| --- | --- |
| Frequency in Hz | Original positive frequency of the bin |
| Relative gain in dB | 20 log₁₀ of the magnitude of Y / X. Unity gain is 0 dB. |
| Phase in degrees | Argument of Y / X between −180° and +180°. A delay of 1 ms gives −90° at 250 Hz. |

The generated sweep sets time zero. Phase retains the uncalibrated path delay.
Treat levels as relative even if the receiving tool labels its axis SPL.

The exporter omits bins with weak or absent excitation, undefined phase
or any nonfinite value. It leaves gaps in the frequency grid and reports
the number of omitted bins in a final comment. Other tools may draw a line
across a gap. If no rows remain, export fails and preserves any existing file.

To check the [fixture](../crates/audio-toolkit-analysis/tests/fixtures/relative.frd)
in [VituixCAD](https://kimmosaunisto.net/Software/VituixCAD/VituixCAD_help_30.html),
open **Tools → Calculator**, drop the file into **A responses** and select
**Scale, Delay, Invert A**. Leave scale and delay at zero, clear **Linear input mag.**
and **Invert**, select **No smoothing** and enable **Show phase**.
VituixCAD 2.0.130.0 drew identical graphs with and without the three comments.
After removing the 1,280 Hz row, the graph also matched with and without
the final `* Omitted bins: 1` comment and headers.
At 80 Hz, 1 kHz and 10 kHz the graph showed about −6, 0 and +6 dB
with phases of 0°, −90° and +90° respectively.

## Derived impulse

Use the impulse to inspect arrivals. Transforming this trace back to the
frequency domain can change both magnitude and phase because the trace
has been filtered, scaled and cropped to the recording tail.

Only `Measured` bins contribute to the impulse. Set all other frequencies
to zero to keep noise outside the swept band from becoming a false peak.
Apply a raised cosine from zero to one over 20–40 Hz and from one to zero
over the top 10% of the upper frequency limit. Mirror the weighted bins
by complex conjugation. Divide the unscaled inverse FFT by the sum of
the taper weights over both halves of the spectrum. If no weight remains,
`impulse()` is empty and `impulse_peak()` returns `None`. The transfer
function and recording remain available. A silent input with adequate
excitation still produces a full trace of zeros.

An isolated sample-aligned delay then peaks at its signed gain at every
tested rate. The pulse spans multiple frames. Nearby taps overlap, and a
filtered path's peak need not equal its DC gain.

Even without noise, the largest sidelobe of a unit pulse from 1 ms onward
measured 0.00197–0.00212, about −54 dB relative to the peak. The test
allows 0.0025. A reflection around −55 dB can blend into that ringing
in the first few milliseconds.

Keep delays from zero through the last frame of the tail, inclusive. Padding
by at least the tail length keeps negative-time energy from wrapping into
that interval.

## Deterministic checks

Run `cargo test -p audio-toolkit-analysis --test stream noise:: --release -- --nocapture`.
The [fixture](../crates/audio-toolkit-analysis/tests/stream/noise.rs) adds
the same seeded uniform noise to a −30 dBFS sweep on each run. A three-tap
low-pass filter [0.125, 0.25, 0.125] centers the direct arrival at frame 513.
A quarter-strength copy follows 2,048 frames later. The reference magnitude
includes both the filter and interference from the reflection.

The table compares the original inverse (d99e387) with the band-limited
inverse. Each cell gives the largest absolute false arrival before → after,
excluding 1 ms around each arrival. The disconnected input has no exclusions.

| Rate | Noise peak 0.00001 | 0.0001 | 0.003 | Disconnected, 0.0001 |
| --- | --- | --- | --- | --- |
| 44.1 kHz | 0.000052 → 0.000812 | 0.000515 → 0.000819 | 0.015460 → 0.001643 | 0.000515 → 0.000044 |
| 48 kHz | 0.000101 → 0.000819 | 0.001012 → 0.000832 | 0.030375 → 0.001597 | 0.001013 → 0.000037 |
| 96 kHz | 0.000862 → 0.000926 | 0.008619 → 0.000930 | 0.258562 → 0.001414 | 0.008619 → 0.000031 |
| 192 kHz | 0.002070 → 0.001118 | 0.020704 → 0.001115 | 0.621123 → 0.001521 | 0.020704 → 0.000021 |

The tradeoff is visible at low noise levels, where the band-limited pulse's
sidelobes can exceed the old noise floor. Require false arrivals below 0.7%
of the measured direct peak and disconnected peaks below 0.0001. To isolate
added noise, also subtract the clean response of the same path sample by
sample. Across the entire impulse, require the largest absolute difference
to stay below the injected noise peak for this playback level and fixture.
At noise peak 0.003 the worst difference was 0.001325.

At the highest noise level, the peak
moved from frame 29,938 at 96 kHz and 24,959 at 192 kHz to frame 513. All
other connected cases peaked at 513 before and after. Allow one frame of
error and a reflection/direct amplitude ratio within 0.01 of 0.25.

RMS magnitude error across all 100 Hz–10 kHz bins stayed the same to the
precision shown. Values in each row follow the noise levels above, quietest first.

| Rate | RMS error in dB, before and after |
| --- | --- |
| 44.1 kHz | 0.0059, 0.0586, 1.8413 |
| 48 kHz | 0.0053, 0.0535, 1.6658 |
| 96 kHz | 0.0031, 0.0313, 0.9480 |
| 192 kHz | 0.0021, 0.0211, 0.6366 |
| Limits | 0.01, 0.1, 2.0 |

For a clean gain and delay, require timing within one frame and peak gain
and magnitude at 100 Hz, 1 kHz and 10 kHz within 0.1 dB. Require phase
within 0.001 radians of the known delay at those bins. Repeat with zero
and 481 ms of lead-in. At 48 kHz, the noisy-path test also checks the
complex ratio against direct Fourier sums near 30 Hz, at 12 kHz and at
19.5 kHz, including both impulse tapers.

### Edge experiment

The earlier inverse in `57f913a` used a denominator floor of −50 dB.
At 48 kHz with noise peak 0.0001, RMS magnitude error from 19.5 to 20 kHz
was 1.18 dB. Adding 5 ms half-cosine fades at both ends of playback raised
it to 1.66 dB. Keeping playback unchanged and raising the power floor to
−30 dB raised it to 3.47 dB. At the lower edge (20–40 Hz), the errors
were 0.003594, 0.003598 and 0.003594 dB respectively. The largest false
arrival was 0.000832 in all three runs. We kept the original sweep and
replaced the floor with an explicit excitation flag to avoid biasing weak bins.

To repeat the experiment on that revision, change the frequency bounds in
`rms_magnitude_error_db` to each edge interval and run the fixture above.
For the fade run, multiply the generated samples by
`(1 − cos(π min(t / 5 ms, 1))) / 2`, where t is the time to the nearer
sweep boundary. For the stronger floor, use the unmodified sweep and
multiply the maximum bin power by 0.001 instead of 0.00001.

## Tail and retry

Capture rejects a known minimum round trip longer than the tail before
playback. Analysis returns `Truncated` if the recording's minimum round trip
exceeds the tail or the backend reported signal still in flight on the selected
input. A delay equal to the tail fits. The samples and full-scale warning
survive a retry. Recovering the missing return requires another sweep with
a longer tail.

With hardware, energy at the end could be noise or a continuing response,
and a quiet ending cannot exclude a later reflection. Without backend
evidence, analysis uses the available samples. A successful result cannot
prove the return was complete or that the largest sample is a real arrival.
