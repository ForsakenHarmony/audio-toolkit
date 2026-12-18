// Project tree, A/B selection, plot legends and Inspector.
const angles = ['#ffe2ef', '#ffb9e2', '#f290dc', '#db82fa', '#b099ff', '#8d99ff', '#678fff'];
const threshold = 0.8;
const lowCoherence = (u, m) => quality(u, m) < threshold;
const seats = ['#f6c970', '#85d49e', '#fa8f9b'];
const legends = [];
let second;
let readings = [];
let counter = 0;
const shown = new Set([live]),
  files = new Map();
const tree = body('project').querySelector('.tree');

function folder(parent, name) {
  const branch = document.createElement('details');
  branch.open = true;
  branch.innerHTML = '<summary>' + name + '</summary><div></div>';
  parent.append(branch);
  return branch.lastChild;
}
const root = folder(tree, $('#projectName').textContent),
  streams = folder(root, 'Live inputs');
const measurements = folder(root, 'Measurements'),
  horizontal = folder(measurements, 'Horizontal · 1 m');
const positions = folder(measurements, 'Listening area'),
  takes = folder(measurements, 'Saved traces');

function syncTree() {
  for (const [m, el] of files) {
    el.classList.toggle('selected', selected === m);
    el.querySelector('.file span').textContent = m.name;
    el.querySelector('.peak').textContent = m.arrival.toFixed(2) + ' ms';
    const eye = el.querySelector('.eye'),
      on = shown.has(m);
    eye.innerHTML = icon(on ? 'eye' : 'hidden');
    eye.setAttribute('aria-pressed', on);
    eye.title = (on ? 'Hide ' : 'Show ') + m.name;
    eye.setAttribute('aria-label', eye.title);
  }
  badge('project', shown.size + ' shown');
  badge('inspector', selected === live ? 'Live' : selected.source);
  syncTraces();
}

function addFile(parent, m) {
  const el = document.createElement('div');
  el.className = 'leaf';
  el.style.setProperty('--color', m.color);
  el.innerHTML =
    '<button class="file"><span></span><span class="peak"></span></button><button class="eye" aria-label="Toggle trace"></button>';
  el.firstChild.onclick = (e) => chooseTrace(m, e.shiftKey);
  el.lastChild.onclick = () => {
    if (shown.has(m)) {
      if (shown.size === 1) {
        hint('Keep one measurement visible');
        return;
      }
      shown.delete(m);
      if (selected === m) selected = shown.values().next().value;
    } else shown.add(m);
    syncTree();
    paint();
  };
  files.set(m, el);
  parent.append(el);
}
addFile(streams, live);
for (const [i, angle] of [0, 15, 30, 45, 60, 75, 90].entries()) {
  const m = {
    ...live,
    name: angle + '° ' + (angle ? 'Off-axis' : 'On-axis'),
    angle,
    color: angles[i],
    arrival: 2.94 + angle * 0.002,
    delay: 2.94,
    source: 'C00' + (i + 1),
  };
  addFile(horizontal, m);
  if (angle === 30) shown.add(m);
}
for (const [i, name] of ['Front row', 'Center', 'Rear fill'].entries()) {
  addFile(positions, {
    ...live,
    name,
    angle: 10 + i * 13,
    arrival: 7 + i * 4,
    delay: 6.96 + i * 4,
    color: seats[i],
    input: 3,
    source: 'C0' + String(i + 8).padStart(2, '0'),
  });
}

function showOnly(list) {
  shown.clear();
  for (const m of list) shown.add(m);
  syncTree();
  paint();
}
$('#onlyLive').onclick = () => {
  selected = live;
  showOnly([live]);
};
$('#all').onclick = () => showOnly(files.keys());
$('#solo').onclick = () => showOnly([selected]);
$('#capture').onclick = () => {
  counter++;
  const background = getComputedStyle(document.documentElement).getPropertyValue('--bg').trim();
  const m = {
    ...live,
    source: 'C' + String(counter + 10).padStart(3, '0'),
    name: 'Mic ' + live.input + ' · Take ' + counter,
    color: nextTraceColor(files.keys(), shown, background),
  };
  addFile(takes, m);
  selected = m;
  shown.add(m);
  syncTree();
  paint();
  for (let el = takes; el; el = el.parentElement) if (el.tagName === 'DETAILS') el.open = true;
  files.get(m).scrollIntoView({ block: 'nearest' });
  hint('Saved ' + m.name + ' under Measurements / Saved traces');
};
// Measure actual label widths so adding a trace never pushes out the plot controls.

function fitLegend(el) {
  const entries = [...el.querySelectorAll('.trace-key')],
    more = el.lastElementChild;
  if (!more) return;
  el.classList.remove('names-only');
  for (const entry of entries) entry.hidden = false;
  more.hidden = true;
  const available = el.clientWidth;
  const total = () => entries.reduce((sum, e) => sum + e.getBoundingClientRect().width, 0);
  let used = total();
  if (used > available) {
    el.classList.add('names-only');
    used = total();
  }
  let count = entries.length;
  if (used > available) {
    more.hidden = false;
    do {
      const entry = entries[--count];
      used -= entry.getBoundingClientRect().width;
      more.textContent = '+' + (entries.length - count) + ' more';
      entry.hidden = true;
    } while (count && used + more.offsetWidth > available);
    more.title = entries
      .slice(count)
      .map((e) => e.firstChild.data)
      .join('\n');
  }
}

function setupLegends() {
  const observer = new ResizeObserver((entries) => entries.forEach(({ target }) => fitLegend(target)));
  for (const id of ['magnitude', 'phase']) {
    const el = panels[id].querySelector('.trace-keys');
    legends.push(el);
    observer.observe(el);
  }
  document.fonts.addEventListener('loadingdone', () => legends.forEach(fitLegend));
}

function chooseTrace(m, asB) {
  if (asB && m === selected && !second) {
    hint('Shift-click another measurement to set B');
    return;
  }
  shown.add(m);
  if (asB) {
    if (m === selected) selected = second;
    second = m;
  } else {
    if (m === second) second = selected;
    selected = m;
  }
  syncTree();
  paint();
}

function sourceDetails() {
  const pair = second ? [selected, second] : [selected];

  function detail(label, value, shared = false) {
    const cells = pair.map(value);
    const common = shared && second && cells[0] === cells[1];
    return (
      '<tr><th scope="row">' +
      label +
      '</th>' +
      (common ? '<td colspan="2">' + cells[0] + '</td>' : cells.map((v) => '<td>' + v + '</td>').join('')) +
      '</tr>'
    );
  }
  return `<table class="source-data" aria-label="Trace details">
   <thead><tr><th scope="col">Details</th>
    ${pair.map((m, i) => '<th scope="col" style="--color:' + m.color + '" title="' + m.name + '">' + 'AB'[i] + '</th>').join('')}
   </tr></thead>
   <tbody>
    ${detail('Coherence', (_, i) => '<b id="coherence' + 'AB'[i] + '"></b>')}
    ${detail('Capture', (m) => m.source || 'Live input')}
    ${detail('Arrival', (m) => m.arrival.toFixed(2) + ' ms')}
    ${detail('Ref delay', (m) => (m === live ? '<span id="liveDelay"></span>' : m.delay.toFixed(2) + ' ms'))}
    ${detail('In / Ref', (m) => m.input + ' / 4', true)}
    ${detail('Rate', () => '48 kHz', true)}
   </tbody></table>`;
}

function syncTraces() {
  if (!shown.has(second) || second === selected) second = [...shown].find((m) => m !== selected);
  for (const [m, el] of files) {
    const role = m === selected ? 'A' : m === second ? 'B' : '';
    const button = el.querySelector('.file');
    button.dataset.role = role;
    button.title = m.name + ' · Click for A · Shift-click for B';
    button.setAttribute('aria-label', (role ? role + ' · ' : '') + m.name);
  }
  const traces = [
    selected,
    ...(second ? [second] : []),
    ...[...shown].filter((m) => m !== selected && m !== second),
  ];
  $('#impulseKeys').innerHTML = traces
    .slice(0, 2)
    .map((m, i) => '<span style="--color:' + m.color + '" title="' + m.name + '">' + 'AB'[i] + '</span>')
    .join('');
  const inspector = body('inspector');
  inspector.innerHTML = `
   <div class="group cursor-heading">Cursor <b id="freq"></b></div>
   <div class="compare-table">
    <div class="compare-row table-head"><span>Trace</span><span>dB</span><span>Phase °</span></div>
    <div class="trace-list"></div>
    ${second ? '<div class="compare-row delta"><span>Δ B − A</span><b id="deltaGain"></b><b id="deltaPhase"></b></div>' : ''}
   </div>
   <div class="coherence-key"></div>
   ${sourceDetails()}`;
  for (const el of legends) el.replaceChildren();
  readings = traces.map((m, i) => {
    const entry = document.createElement(i === 0 ? 'div' : 'button');
    entry.className = 'compare-row';
    entry.style.setProperty('--color', m.color);
    entry.innerHTML =
      '<span class="trace-name"><i>' + (i < 2 ? 'AB'[i] : '') + '</i>' + m.name + '</span><b></b><b></b>';
    entry.title = i === 0 ? 'Reference A · ' + m.name : 'Compare ' + m.name + ' against A';
    if (i > 0) entry.onclick = () => chooseTrace(m, i > 1);
    if (i === 1) entry.title = 'Swap A and B';
    inspector.querySelector('.trace-list').append(entry);
    const fields = legends.map((el) => {
      const key = document.createElement('button');
      key.className = 'trace-key';
      key.style.setProperty('--color', m.color);
      key.title = m.name + ' · Click for A · Shift-click for B';
      key.innerHTML = m.name + '<b></b>';
      key.onclick = (e) => chooseTrace(m, e.shiftKey);
      el.append(key);
      return key.lastChild;
    });
    return {
      m,
      fields,
      entry,
      values: entry.querySelectorAll('b'),
      coherence: i < 2 ? $('#coherence' + 'AB'[i]) : null,
    };
  });
  for (const el of legends) {
    const more = document.createElement('button');
    more.className = 'more-traces';
    more.onclick = () => {
      $('.slot.max')?.classList.remove('max');
      if (panels.inspector.parentNode === spare) {
        const target =
          panels.impulse.parentElement === spare ? el.closest('.slot') : panels.impulse.parentElement;
        changeView(target, 'inspector');
      }
      updateHeaders();
      activate(panels.inspector);
      inspector.scrollTop = 0;
      inspector.querySelector('.trace-list').scrollTop = 0;
    };
    el.append(more);
    fitLegend(el);
  }
  updateDelay();
}

function readouts() {
  $('#freq').textContent = format(cursor);
  const available = hasData(cursor),
    key = $('.coherence-key');
  key.classList.toggle('no-data', !available);
  key.textContent = available
    ? 'Low coherence < ' + threshold * 100 + '%'
    : 'No data above ' + nyquistHz / 1000 + ' kHz';
  for (const r of readings) {
    const q = available ? quality(cursor, r.m) : null;
    r.low = available && q < threshold;
    if (r.coherence) {
      r.coherence.textContent = available ? (100 * q).toFixed(1) + '%' : '—';
      r.coherence.classList.toggle('unreliable', r.low);
    }
    r.entry.classList.toggle('unreliable', r.low);
    for (const field of r.fields) field.parentElement.classList.toggle('unreliable', r.low);
    r.gain = available ? magnitude(cursor, r.m) : null;
    r.phase = available ? phase(cursor, r.m) : null;
    const gain = available ? signed(r.gain, 2) : '—',
      angle = available ? signed(r.phase, 1) : '—';
    r.fields[0].textContent = available ? gain + ' dB' : '—';
    r.fields[1].textContent = available ? angle + '°' : '—';
    r.values[0].textContent = gain;
    r.values[1].textContent = angle;
  }
  if (second) {
    const [a, b] = readings;
    $('.delta').classList.toggle('unreliable', a.low || b.low);
    $('#deltaGain').textContent = available ? signed(b.gain - a.gain, 2) : '—';
    $('#deltaPhase').textContent = available ? signed(((b.phase - a.phase + 540) % 360) - 180, 1) : '—';
  }
}
