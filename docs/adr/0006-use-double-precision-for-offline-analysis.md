# Keep recordings in `f32` and use double precision for offline analysis

A project can keep many recordings. Each sweep keeps the generated stimulus and every selected input. Using `f64` for those samples would double their storage. A measurement can also become a [source for later calculations](0004-keep-direct-sources-of-derived-results.md), where rounding errors can accumulate.

## Acquisition and recordings

Use `f32` for real-time audio buffers, generated samples and [immutable recordings](0003-retain-recordings-independently-of-analysis.md). Acquisition and stimulus generation can use `f64` for intermediate calculations such as sweep phase. Keep the actual generated samples so analysis can use the same reference on every retry.

Check [full scale](0002-separate-audio-units-from-display-scales.md) in the device format before converting input to `f32` at the CPAL boundary. Every signed 24-bit PCM sample divided by 2²³ is exactly representable in `f32`. Converting 32-bit integer or `f64` input can lose precision. Widening the recording later cannot recover it.

## Offline analysis and results

Use `f64` for real values and `Complex64` for complex values throughout offline analysis. For [sweep analysis](../sweep-analysis.md), widen the recorded input and reference directly into zero-padded FFT buffers. This avoids separate full-length copies of the samples.

Keep impulse amplitudes and times, frequencies and complex transfer estimates in double precision. Compute magnitude and phase at that precision too. Format readouts directly from the results and narrow values only where a rendering API requires `f32`.

The [sweep benchmarks](https://github.com/ForsakenHarmony/audio-toolkit/pull/50) showed less rounding on a clean loopback at the cost of more analysis time and peak memory. On a noisy path, the measured error barely changed.

This decision covers in-memory samples and offline results. It leaves project file encoding and the precision of future live analysis open.
