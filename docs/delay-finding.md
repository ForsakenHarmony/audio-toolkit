# Finding delay

## Smaart delay finding for subwoofers

[Smaart v8.5 introduced Advanced Delay Finder](https://downloads.rationalacoustics.com/documentation/smaart-v8/Smaart-v8.5-Release-Overview.pdf#page=8) with an interactive impulse response (IR) plot and optional bandpass filtering. [Smaart LE v9.1](https://downloads.rationalacoustics.com/documentation/smaart-v9/Smaart_LE_v9.1_User_Guide.pdf#page=72) shares FFT size and averaging between both finders. The default 64K FFT spans 1.365 s at 48 kHz, with averaging off. Rational Acoustics recommends a window at least three times the expected delay and suggests averaging in noise.

**Subwoofer timing.** Delay Finder locates the [highest IR peak relative to the reference signal](https://downloads.rationalacoustics.com/documentation/smaart-v8/Smaart-v8-User-Guide.pdf#page=137). The basic dialog already offers [envelope time curve (ETC) peak detection](https://downloads.rationalacoustics.com/documentation/smaart-v9/Smaart_LE_v9.1_User_Guide.pdf#page=72). An envelope peak can fall between IR lobes. [Rational Acoustics reports](https://downloads.rationalacoustics.com/documentation/smaart-v8/Smaart-v8-User-Guide.pdf#page=177) that ETC can work better than the logarithmic IR for subs and recommends watching the live ETC alongside phase and magnitude while adjusting the processor.

**At the crossover**, [Advanced](https://downloads.rationalacoustics.com/documentation/smaart-v9/Smaart_LE_v9.1_User_Guide.pdf#page=74) can isolate one octave around a chosen frequency. The operator can move the peak cursor, store main and sub times and compare them against a chosen zero. **Insert** sets the selected measurement’s reference delay. Crossover phase alignment still requires [checking the responses together](https://downloads.rationalacoustics.com/documentation/smaart-v8/Smaart-v8-User-Guide.pdf#page=177).

The [Advanced Delay Finder guide](https://support.rationalacoustics.com/support/solutions/articles/150000188314-advanced-delay-finder-a-guide) and the LE v9.1 manual leave the details of peak interpolation and any subwoofer-specific estimator unspecified.

## Compare delay estimates for full-range loudspeakers and subwoofers

A [longer observation and a band-pass filter](https://support.rationalacoustics.com/support/solutions/articles/150000188314-advanced-delay-finder-a-guide) address different problems. A longer observation captures more cycles. A filter isolates the band of interest, but can change the timing of the peak. A [subwoofer's impulse peak can occur well after the start of the response](https://www.roomeqwizard.com/betahelp/help/html/analysis.html).

Even a long recording of a steady 80 Hz tone cannot distinguish delays one cycle (12.5 ms) apart. [Issue #144](https://github.com/ForsakenHarmony/audio-toolkit/issues/144) compares arrival estimates using [recordings with known delays](https://github.com/ForsakenHarmony/audio-toolkit/issues/139). The [choice of crossover settings](roadmap.md#milestone-5-predict-and-verify-alignment) also depends on how the responses sum.
