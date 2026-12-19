const stack = document.getElementById('frequencyStack');
const compact = matchMedia('(max-height: 660px)');

function foldHistory(folded = current === layouts[0] && compact.matches) {
  stack.classList.toggle('strip', folded);
  $('#foldHistory')?.setAttribute('aria-expanded', !folded);
}

function setupHistory() {
  $('#historybar').insertAdjacentHTML(
    'beforeend',
    '<button id="foldHistory" aria-label="Toggle spectrograph"></button>',
  );
  $('#foldHistory').onclick = () => foldHistory(!stack.classList.contains('strip'));
  compact.addEventListener('change', () => {
    // Only the three-plot Compare stack needs to collapse on short screens.
    if (current === layouts[0]) foldHistory();
    else if (layouts[0].state) delete layouts[0].state.folded;
  });
  foldHistory();
}
// A rolling one-minute buffer. Looking back holds a snapshot until Live is pressed.
const bins = 900,
  fps = 20,
  rows = 60 * fps;
const dataBins = Math.ceil(bins * dataEnd);
const tape = document.createElement('canvas');
tape.width = bins;
tape.height = rows;
const buffer = tape.getContext('2d'),
  strip = buffer.createImageData(dataBins, 1);
const samples = Array.from({ length: rows }, () => new Float32Array(dataBins));
const stops = [
  '#000000',
  '#10161c',
  '#253846',
  '#316e89',
  '#47b3ac',
  '#c1de76',
  '#ffaf54',
  '#fb5941',
  '#fff1b1',
];
$('#ramp').style.background = 'linear-gradient(to right,' + stops.join(',') + ')';
const colors = Array.from({ length: 256 }, (_, i) => {
  const t = (i / 255) * (stops.length - 1),
    a = Math.min(stops.length - 2, Math.floor(t));
  const rgb = (j, k) => parseInt(stops[j].slice(k, k + 2), 16);
  return [1, 3, 5].map((k) => round(rgb(a, k) * (1 - t + a) + rgb(a + 1, k) * (t - a)));
});
let head = 0,
  tick = rows,
  back = 0,
  held = false,
  age = 0,
  span = 10;
const index = (ago) => (head + ago) % rows;
// The history slider sits over a time-ordered view of the same ring buffer.

function makeOverview() {
  const scrub = $('#scrub'),
    spanSelect = $('#span');
  scrub.insertAdjacentHTML(
    'beforebegin',
    '<button class="zoom" title="Zoom out">−</button><button class="zoom" title="Zoom in">+</button><div id="overview"><canvas></canvas></div>',
  );
  const overview = $('#overview'),
    canvas = overview.firstElementChild,
    ctx = canvas.getContext('2d');
  overview.append(scrub);
  const buttons = all('#historybar .zoom');
  buttons.forEach(
    (button, i) =>
      (button.onclick = () => {
        spanSelect.selectedIndex += i === 0 ? 1 : -1;
        spanSelect.dispatchEvent(new Event('change'));
      }),
  );
  return () => {
    const w = overview.clientWidth,
      h = overview.clientHeight;
    if (!w || !h) return;
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }
    ctx.setTransform(0, -h / bins, -w / rows, 0, w, h);
    const first = index(0),
      count = rows - first;
    ctx.drawImage(tape, 0, first, bins, count, 0, 0, bins, count);
    if (first) ctx.drawImage(tape, 0, 0, bins, first, 0, count, bins, first);
    overview.style.setProperty('--right', (100 * back) / 60 + '%');
    overview.style.setProperty('--span', (100 * span) / 60 + '%');
    buttons[0].disabled = spanSelect.selectedIndex === spanSelect.length - 1;
    buttons[1].disabled = spanSelect.selectedIndex === 0;
  };
}
const drawOverview = makeOverview();

function sample(t, row) {
  const data = samples[row],
    beat = t * 1.86,
    kick = exp(-6 * (beat % 1)),
    snare = exp(-9 * ((beat + 0.95) % 2));
  const pitch = 110 * 2 ** ([0, 5, 7, 3, 0, -2, -5, 7][Math.floor(beat / 2) % 8] / 12);
  let seed = round(t * 5000) + 7,
    grain = 0;
  const noise = () => (seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 4294967296 - 0.5;
  for (let i = 0; i < dataBins; i++) {
    const u = fromPlot(i / bins),
      f = freq(u),
      k = round(f / pitch);
    const harmonic =
      k > 0 && k <= 23 ? Math.max(0, 32 - 8 * log(k)) * exp(-(((f - k * pitch) / (3 + k * 2)) ** 2)) : 0;
    grain = 0.85 * grain + noise() * 5;
    const power =
      -67 +
      5 * sin(45 * u) +
      4 * cos(16 * u) +
      4 * sin(t * 3) +
      grain +
      noise() * 9 -
      23 * ((2 * i) / bins - 1) ** 8 +
      23 * kick * exp(-(((u - 0.16) / 0.07) ** 2)) +
      7 * kick +
      12 * snare +
      harmonic +
      7 * sin(beat * PI) ** 6 * exp(-(((u - 0.85) / 0.1) ** 2));
    data[i] = power;
    const color = colors[clamp(round((power + 85) * 4.25), 0, 255)],
      j = i * 4;
    strip.data[j] = color[0];
    strip.data[j + 1] = color[1];
    strip.data[j + 2] = color[2];
    strip.data[j + 3] = 255;
  }
  buffer.putImageData(strip, 0, row);
}
for (let i = 0; i < rows; i++) sample((tick - i) / fps, i);

function seek(seconds, hold = true) {
  held = hold;
  back = clamp(seconds, 0, 60 - span);
  age = hold ? back + span / 2 : 0;
  $('#scrub').value = back;
  $('#follow').classList.toggle('held', hold);
  paint();
}
$('#span').onchange = (e) => {
  span = parseInt(e.target.value);
  $('#scrub').max = 60 - span;
  seek(back, held);
};
$('#follow').onclick = () => seek(0, false);
$('#scrub').oninput = (e) => seek(+e.target.value);
body('history')
  .querySelector('canvas')
  .addEventListener(
    'wheel',
    (e) => {
      e.preventDefault();
      const delta = Math.abs(e.deltaY) > Math.abs(e.deltaX) ? e.deltaY : e.deltaX;
      const next = back + delta * (e.deltaMode === 0 ? 0.01 : 0.3);
      seek(next, next > 0);
    },
    { passive: false },
  );
const plotData = () => samples[index(clamp(round(age * fps), 0, rows - 1))];

function advanceHistory() {
  if (held) return;
  for (let i = 0; i < 2; i++) {
    head = (head + rows - 1) % rows;
    sample(++tick / fps, head);
  }
}
