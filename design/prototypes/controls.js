// Live and Transfer controls simulate hardware without opening an audio device.
// Allocate half the bar to the upper 20 dB, including the peak and clip zones.
const meterPosition = (db) => clamp(db < -20 ? (db + 60) * 1.25 : 100 + db * 2.5, 0, 100) + '%';
const metersByName = {};
let rampStart = null;

function setDelay(value, refresh = syncTree) {
  live.delay = clamp(round(value * 100) / 100, 0, 25);
  $('#delay').value = live.delay.toFixed(2);
  $('#offset').textContent = signed(live.arrival - live.delay, 2) + ' ms';
  refresh();
  paint();
}
$('#align').onclick = () => {
  setDelay(live.arrival);
  hint('Reference aligned at ' + live.delay.toFixed(2) + ' ms');
};
$('#less').onclick = () => setDelay(live.delay - 0.01);
$('#more').onclick = () => setDelay(live.delay + 0.01);
$('#delay').onchange = (e) => setDelay(e.target.valueAsNumber || 0);
$('#input').onchange = (e) => {
  const i = e.target.selectedIndex;
  live.input = i + 1;
  live.name = 'Mic ' + live.input + ' · Live';
  live.arrival = [2.94, 3.04, 7.65][i];
  live.angle = [0, 30, 15][i];
  $('#mic').textContent = 'Meas · IN ' + live.input;
  selected = live;
  shown.add(live);
  setDelay(live.delay);
};

function updateDelay() {
  const cell = $('#liveDelay');
  if (cell) cell.textContent = live.delay.toFixed(2) + ' ms';
  $('#delayUnits').textContent = round(live.delay * 48) + ' smp · ' + (live.delay * 0.343).toFixed(2) + ' m';
  fitImpulse();
}

function setupDelay() {
  const field = $('#delay'),
    control = field.parentElement;
  field.title = 'Drag sideways to adjust · Click to type';
  field.onkeydown = (e) => {
    if (e.key === 'Escape') {
      e.stopPropagation();
      field.value = live.delay.toFixed(2);
      field.blur();
    } else if (e.key === 'Enter') field.blur();
  };
  let drag = null;
  control.onpointerdown = (e) => {
    if (e.button !== 0 || !e.isPrimary) return;
    if (e.target === field && document.activeElement === field) return;
    if (e.target === field) e.preventDefault();
    if (document.activeElement === field) field.blur();
    drag = { id: e.pointerId, x: e.clientX, value: live.delay, moved: false };
    e.target.setPointerCapture(e.pointerId);
  };
  control.onpointermove = (e) => {
    if (drag?.id !== e.pointerId) return;
    const dx = e.clientX - drag.x;
    if (!drag.moved) {
      if (Math.abs(dx) < 3) return;
      drag.moved = true;
      // Release on the group so a drag from a button doesn't also click it.
      control.setPointerCapture(e.pointerId);
      control.classList.add('dragging');
    }
    setDelay(drag.value + round(dx) * Number(field.step), updateDelay);
  };
  control.onpointerup = control.onpointercancel = (e) => {
    if (drag?.id !== e.pointerId) return;
    if (e.type === 'pointercancel') setDelay(drag.value, updateDelay);
    else if (!drag.moved && e.target === field) {
      field.focus();
      field.select();
    }
    control.classList.remove('dragging');
    drag = null;
  };
}

function setupTransfer() {
  $('#coh').title =
    'Overlay coherence for trace A · Dashed segments indicate coherence below ' + threshold * 100 + '%';
  setupDelay();
  for (const name of ['mic', 'ref']) {
    const bar = $('#' + name + 'Meter');
    bar.innerHTML = '<i class="peak-hold"></i>';
    const clip = document.createElement('button');
    clip.className = 'clip';
    clip.textContent = 'Clip';
    clip.title = 'Clear held clip indicator';
    clip.setAttribute('aria-label', 'Reset ' + name + ' clip indicator');
    clip.onclick = () => clip.classList.remove('clipped');
    bar.previousElementSibling.append(clip);
    metersByName[name] = { bar, clip, peak: -60, until: 0 };
  }
  $('#transfer').style.setProperty('--meter-warning', meterPosition(-6));
  $('#transfer').style.setProperty('--meter-clip', meterPosition(-1.5));
  $('#refMeter').insertAdjacentHTML(
    'afterend',
    '<div class="meter-scale">' +
      [-60, -40, -20, -12, -6, 0]
        .map((db) => '<span style="left:' + meterPosition(db) + '">' + db + '</span>')
        .join('') +
      '</div>',
  );
}

function transport() {
  $('#pause').textContent = paused ? 'Resume' : 'Pause';
  $('#pause').disabled = !generated;
  $('#noise').setAttribute('aria-checked', generated);
  $('#switch-state').textContent = generated ? 'On' : 'Off';

  $('#state').textContent = !generated ? '○ Hold' : paused ? 'Ⅱ Paused' : '● Live';
  badge('transport', !generated ? 'Hold' : paused ? 'Paused' : 'Running');
  paint();
}
$('#pause').onclick = () => {
  paused = !paused;
  transport();
};
for (const id of ['output', 'smooth', 'avg']) $('#' + id).oninput = () => paint();

function setupLive() {
  const toggle = $('#noise');
  toggle.onclick = () => {
    generated = !generated;
    rampStart = generated ? performance.now() : null;
    if (!generated) for (const state of Object.values(metersByName)) state.peak = -60;
    transport();
  };
}

function meters(level) {
  const now = performance.now();
  const fraction = rampStart === null ? 1 : clamp((now - rampStart) / 1000, 0, 1);
  $('#rampState').textContent = fraction < 1 ? 'Fade in · ' + round(100 * fraction) + '%' : 'Fade in · 1 s';
  if (fraction === 1) rampStart = null;
  const gain = generated ? level + 20 * Math.log10(Math.max(0.001, fraction)) : -100;
  for (const [name, db] of [
    ['mic', gain - 2 + 2 * sin(4 * live.t)],
    ['ref', gain + 1.5 + sin(5 * live.t) + 4.5 * Math.max(0, sin(live.t * 2)) ** 16],
  ]) {
    const state = metersByName[name];
    if (db >= state.peak || now >= state.until) {
      state.peak = db;
      state.until = now + 1500;
    }
    state.bar.style.setProperty('--peak', meterPosition(db));
    state.bar.style.setProperty('--hold', meterPosition(state.peak));
    if (db >= 0) state.clip.classList.add('clipped');
    $('#' + name + 'DB').textContent = generated ? signed(db) + ' dBFS' : '−∞ dBFS';
  }
}

function setupDevice() {
  const chip = $('header .device');
  const dialog = $('#deviceStatus');
  chip.onclick = () => dialog.showModal();
  const status = dialog.querySelector('select');
  status.onchange = () => {
    const state = status.selectedIndex;
    const rate = state === 1 ? '44.1 kHz' : '48 kHz';
    $('#deviceRate').textContent = rate;
    $('#latency').textContent = state === 2 ? '17.6 ms' : '7.4 ms';
    $('#dropouts').textContent = state === 2 ? '3 in 60 s' : '0 in 60 s';
    chip.querySelector('span').textContent = [rate, 'Rate mismatch', '3 dropouts'][state];
    chip.classList.toggle('fault', !!state);
    dialog.querySelector('p').textContent = [
      'Device and project rates match.',
      'The device rate differs from the project rate.',
      'Three audio buffers were lost in the last minute.',
    ][state];
  };
  status.onchange();
}
