# Finding delay

## Smaart delay finding for subwoofers

[Smaart v8.5 introduced Advanced Delay Finder](https://downloads.rationalacoustics.com/documentation/smaart-v8/Smaart-v8.5-Release-Overview.pdf#page=8) with an interactive impulse response (IR) plot and optional bandpass filtering. [Smaart LE v9.1](https://downloads.rationalacoustics.com/documentation/smaart-v9/Smaart_LE_v9.1_User_Guide.pdf#page=72) shares FFT size and averaging between both finders. The default 64K FFT spans 1.365 s at 48 kHz, with averaging off. Rational Acoustics recommends a window at least three times the expected delay and suggests averaging in noise.

**Subwoofer timing.** Delay Finder locates the [highest IR peak relative to the reference signal](https://downloads.rationalacoustics.com/documentation/smaart-v8/Smaart-v8-User-Guide.pdf#page=137). The basic dialog already offers [envelope time curve (ETC) peak detection](https://downloads.rationalacoustics.com/documentation/smaart-v9/Smaart_LE_v9.1_User_Guide.pdf#page=72). An envelope peak can fall between IR lobes. [Rational Acoustics reports](https://downloads.rationalacoustics.com/documentation/smaart-v8/Smaart-v8-User-Guide.pdf#page=177) that ETC can work better than the logarithmic IR for subs and recommends watching the live ETC alongside phase and magnitude while adjusting the processor.

**At the crossover**, [Advanced](https://downloads.rationalacoustics.com/documentation/smaart-v9/Smaart_LE_v9.1_User_Guide.pdf#page=74) can isolate one octave around a chosen frequency. The operator can move the peak cursor, store main and sub times and compare them against a chosen zero. **Insert** sets the selected measurement’s reference delay. Crossover phase alignment still requires [checking the responses together](https://downloads.rationalacoustics.com/documentation/smaart-v8/Smaart-v8-User-Guide.pdf#page=177).

The [Advanced Delay Finder guide](https://support.rationalacoustics.com/support/solutions/articles/150000188314-advanced-delay-finder-a-guide) and the LE v9.1 manual leave the details of peak interpolation and any subwoofer-specific estimator unspecified.

## Research ticket for Milestone 3

### Compare delay estimates for full-range loudspeakers and subwoofers

[Issue #144](https://github.com/ForsakenHarmony/audio-toolkit/issues/144)

Part of [#114](https://github.com/ForsakenHarmony/audio-toolkit/issues/114). Choose a default for **Find delay**. Vary the observation length separately from the rule for choosing an arrival. A [longer observation and a band-pass filter](https://support.rationalacoustics.com/support/solutions/articles/150000188314-advanced-delay-finder-a-guide) address different problems. A [subwoofer's impulse peak can occur well after the start of the response](https://www.roomeqwizard.com/betahelp/help/html/analysis.html).

- Compare the largest absolute impulse peak, [envelope peak](https://downloads.rationalacoustics.com/documentation/smaart-v9/Smaart_LE_v9.1_User_Guide.pdf#page=72), onset detection, full-band and band-limited cross-correlation, and phase-based estimates on the same recordings. Vary observation duration, FFT padding, averaging and search band independently. Check whether filtering adds a timing offset.
- Use the [shared fixtures](milestone-3-tickets.md#a15-provide-deterministic-multichannel-live-audio-fixtures) with a known signed fractional delay, inverted polarity, noise, a stronger late reflection and limited excitation. Compare a pure delay with a filtered path at the same delay. Distinguish the known transport delay from the timing of the filtered response in the chosen band.
- Include a subwoofer near an 80 Hz crossover and a tone at 80 Hz. That tone repeats every 12.5 ms, so it cannot distinguish delays one cycle apart. Check that the finder flags ambiguity. Test searches near both ends of the supported range for wraparound.
- Compare estimates from live inputs, replayed captures and sweeps against their own timing references. Record errors, ambiguous or missed arrivals, required history and computation time at each supported rate. Report when the data cannot justify a result.

Propose acceptance tolerances and document where manual selection or another method improves the result. Keep the estimate separate from the [choice of crossover settings](roadmap.md#milestone-5-predict-and-verify-alignment).
