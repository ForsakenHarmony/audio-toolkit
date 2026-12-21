# Sweep analysis

The generated sweep is the reference. Delay includes device and buffering latency.
The magnitude trace covers 20 Hz through the lower of 20 kHz and 45% of the
sample rate. Use 100 Hz to 10 kHz for the noisy-path accuracy figures below.
Accuracy near the edges depends on the return level and background noise.

## Inverse and impulse scale

Pad the recording and playback identically, preserving the lead-in. For recorded
spectrum Y and playback spectrum X, estimate the response inside the swept band
as `Y conj(X) / max(|X|², floor)`. The floor is 0.00001 times the maximum
playback bin power (−50 dB). Zero both positive and negative frequencies
outside the band. Otherwise the weak ultrasonic stimulus at high sample rates
can turn noise into the largest peak in the impulse.

Take magnitude in dB before tapering. For the impulse, use raised cosines from
zero to one over 20–40 Hz and from one to zero over the last 10% of the sweep
band's upper frequency. This softens ringing from the frequency cutoffs.
Divide the unscaled inverse FFT by the sum of
`taper × |X|² / max(|X|², floor)` over both halves of the spectrum. An isolated
sample-aligned delay then peaks at its signed gain at every tested rate.
The pulse spans multiple frames. Nearby taps overlap, and a filtered path's
peak need not equal its DC gain.

Keep delays from zero through the last frame of the tail, inclusive. Padding
by at least the tail length keeps negative-time energy from wrapping into
that interval.

## Deterministic checks

Run `cargo test -p audio-toolkit-measurement --test stream noise:: --release -- --nocapture`.
The [fixture](../crates/audio-toolkit-measurement/tests/stream/noise.rs) adds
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
sidelobes can exceed the old noise floor. Require false arrivals below 0.002
and disconnected peaks below 0.0001. At the highest noise level, the peak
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
and magnitude at 100 Hz, 1 kHz and 10 kHz within 0.1 dB. Repeat with zero
and 481 ms of lead-in.

### Edge experiment

At 48 kHz with noise peak 0.0001, RMS magnitude error from 19.5 to 20 kHz
was 1.18 dB. Adding 5 ms half-cosine fades at both ends of playback raised
it to 1.66 dB. Keeping playback unchanged and raising the power floor to
−30 dB raised it to 3.47 dB. At the lower edge (20–40 Hz),
the errors were 0.003594, 0.003598 and 0.003594 dB respectively. Both
alternatives reduced accuracy at the upper edge without appreciably reducing
false arrivals. Keep the original playback samples and the −50 dB floor.

## Tail and retry

Capture rejects a known minimum round trip longer than the tail before
playback. After capture, a backend can report signal still in flight, as the
fake cable does when its final tap exceeds the tail. Analysis then returns
`Truncated`. The samples and full-scale warning survive a retry. Recovering
the missing return requires another sweep with a longer tail.

With hardware, energy at the end could be noise or a continuing response,
and a quiet ending cannot exclude a later reflection. Without backend
evidence, analysis uses the available samples. A successful result cannot
prove the return was complete or that the largest sample is a real arrival.
