// Simulated responses. u is a normalized logarithmic frequency, with
// 0 at 20 Hz and 1 at 20 kHz. Plot coordinates also include the margins.
const { sin, cos, log, exp, round, PI } = Math;
const clamp = (v, l, h) => Math.max(l, Math.min(v, h));
const freq = (u) => 20 * 1000 ** u,
  position = (f) => log(f / 20) / log(1000);
// Inset the 20 Hz and 20 kHz marks by a fraction of the plot width.
const frequencyInset = 0.04;
const frequencySpan = 1 / (1 - 2 * frequencyInset);
const toPlot = (u) => frequencyInset + u / frequencySpan;
const fromPlot = (x) => (x - frequencyInset) * frequencySpan;
// Keep the full axis available to the cursor, even past the simulated recording.
const nyquistHz = 48000 / 2;
const dataEnd = Math.min(1, toPlot(position(nyquistHz)));
const hasData = (u) => toPlot(u) <= dataEnd;
const format = (u) => round(freq(u)).toLocaleString('en-US') + ' Hz';
const signed = (v, d = 1) => (v > 0 ? '+' : '') + v.toFixed(d).replace('-', '−');
const live = { name: 'Mic 1 · Live', color: traceColors.signal, arrival: 2.94, delay: 2.9, angle: 0, t: 0, input: 1 };
let selected = live,
  cursor = position(1600),
  pinned = false,
  paused = false,
  generated = true;
let smoothing = 0.6,
  averages = 4,
  wrap = 180,
  coh = false;

function magnitude(u, m) {
  const f = freq(u),
    a = m.angle / 30,
    bell = (p, w) => exp(-(((u - position(p)) / w) ** 2));
  return (
    -10 * Math.log10(1 + (49 / f) ** 7) +
    2.5 * bell(69, 0.035) -
    4 * bell(134, 0.024) +
    1.85 * bell(235, 0.034) -
    2.6 * bell(524, 0.019) +
    2 * bell(1100, 0.04) -
    3.4 * bell(2270, 0.023) +
    2.5 * bell(4700, 0.031) -
    4.5 * (f / 20000) ** 3 -
    a * (0.28 + 3 * bell(3300, 0.05) + 6 * (f / 16000) ** 0.93) +
    1.15 * sin(52 * u + a) +
    0.65 * cos(118 * u + a) +
    smoothing * (0.77 * sin(255 * u + a) + 0.51 * sin(535 * u) + 0.37 * cos(925 * u + a)) +
    (0.48 * sin(765 * u + m.t * 3)) / Math.sqrt(averages)
  );
}

function phase(u, m, limit = wrap) {
  const deg =
    145 -
    590 * u -
    113 * Math.atan((u - 0.35) * 15) -
    0.36 * freq(u) * (m.arrival - m.delay) +
    15 * sin(51 * u) +
    8 * sin(95 * u + m.angle / 15) +
    smoothing * 6 * cos(281 * u);
  return deg - 360 * Math.floor((deg + limit) / 360);
}

function quality(u, m = live) {
  const variation = sin(229 * u) + 0.72 * cos(463 * u + m.t) + 0.56 * sin(995 * u - m.t * 0.7);
  // Give the simulated angle measurements distinct low-coherence bands on the plots.
  const dip = 0.683 + m.angle * 0.00045;
  return clamp(
    0.982 -
      0.35 * exp(-u * 16) -
      0.23 * u ** 16 -
      0.29 * exp(-(((u - dip) / 0.016) ** 2)) -
      ((0.006 + 0.045 * (0.5 + 0.5 * cos(49 * u)) ** 2) * variation ** 2) / Math.sqrt(averages),
    0,
    1,
  );
}
