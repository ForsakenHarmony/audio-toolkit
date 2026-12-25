# Audio Toolkit idea pool

This file holds ideas that are not scheduled for active work. The [roadmap](roadmap.md) defines the current sequence, scope, and completion criteria.

Moving an idea into the roadmap requires a user outcome, known prerequisites, and a way to tell when the work is complete. An idea appearing here does not imply a commitment.

## Electrical measurement

- Impedance magnitude and phase
- Thiele-Small extraction
- Amplifier gain linearity, distortion, clipping, and power compression

## Acoustic measurement

- STI and STIPA
- Automatic turntable control
- Pink-noise stimulus generation with a configurable target crest factor

## Projects and analysis

- If a listening-window average and an EQ experiment use the same angles, should editing that selection update both? Revisit reusable groups when the project tree alone makes this hard.
- Compare a full impulse response with a gated version. Both measurements would share one recording but have independent analysis settings.
- Duplicate an average to try different settings while following the same sources. Freeze it to keep its current values and a record of how you calculated them.

## Automation and integration

- User-defined measurement sequences and processing chains
- Turntable and DSP batch automation
- An embedded scripting language, an external API, or both
- Additional DSP hardware integrations
- ASIO and JACK backends
- Network audio through Dante or AES67

## Venue planning

- Venue and system layout
- Speaker placement, angle and splay
- Coverage and interference maps
- Reflection analysis
- Microphone position estimation from delay

## Design modules

- Enclosure modeling for sealed, ported, and bandpass systems
- All-pass filter modeling for driver alignment
- Analog and passive crossover simulation

## Questions to resolve when promoted

- Which DSP platforms should receive first-party integrations?
- Which imported formats have stable enough specifications to support reliably?
- Does automation need an embedded language, an external API, or a command-line client?
- What test equipment and procedures would support an IEC 61672 Class 2 compliance claim?
- Which turntable control protocols are common enough to support?
