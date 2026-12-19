// The workspace owns the pane elements. Layouts store only their arrangement.
const $ = (s) => document.querySelector(s),
  all = (s) => [...document.querySelectorAll(s)];
const icons = {
  expand: 'M2 6V2h4m4 0h4v4M2 10v4h4m4 0h4v-4',
  restore: 'M6 2v4H2m8-4v4h4M6 14v-4H2m8 4v-4h4',
  eye: 'M1 8Q8-2 15 8Q8 18 1 8ZM10 8a2 2 0 1 1-4 0 2 2 0 1 1 4 0',
  hidden: 'M2 2l12 12M4 5L1 8q5 7 11 3M7 3q4 0 8 5l-1 1',
};
const icon = (name) => '<svg aria-hidden="true" viewBox="0 0 16 16"><path d="' + icons[name] + '"/></svg>';
const views = {
  project: 'Project',
  inspector: 'Inspector',
  transfer: 'Transfer',
  magnitude: 'Magnitude',
  phase: 'Phase',
  impulse: 'Impulse',
  history: 'Spectrograph',
  rta: 'RTA',
  transport: 'Live',
};
const slots = all('.slot'),
  panels = {},
  spare = $('#spare');
const body = (id) => panels[id].querySelector('.body');
const badge = (id, text) => (panels[id].querySelector('.badge').textContent = text);
const hint = (text) => ($('#hint').textContent = text);

function activate(panel) {
  for (const el of Object.values(panels)) el.classList.toggle('active', el === panel);
  $('#activeName').textContent = views[panel.id];
}

function changeView(slot, id) {
  const incoming = panels[id],
    outgoing = slot.firstElementChild;
  if (outgoing === incoming) return;
  const origin = incoming.parentElement;
  if (outgoing) origin.append(outgoing);
  slot.append(incoming);
  activate(incoming);
  hint(origin === spare ? 'Opened ' + views[id] : 'Swapped ' + views[id] + ' and ' + views[outgoing.id]);
  updateHeaders();
}

function updateHeaders() {
  for (const panel of Object.values(panels)) {
    const select = panel.querySelector('.name select');
    for (const opt of select.options) {
      if (opt.value === 'reset') continue;
      const swap = opt.value !== panel.id && panels[opt.value].parentElement !== spare;
      opt.textContent = views[opt.value] + (swap ? '  ↔' : '');
    }
    select.value = panel.id;
    const max = panel.parentElement.classList.contains('max'),
      button = panel.querySelector('.maximize');
    button.innerHTML = icon(max ? 'restore' : 'expand');
    button.title = max ? 'Restore pane' : 'Maximize pane';
    button.setAttribute('aria-label', button.title);
  }
}
for (const [id, title] of Object.entries(views)) {
  const panel = $('#pane').content.firstElementChild.cloneNode(true);
  panels[id] = panel;
  panel.id = id;
  const select = panel.querySelector('select');
  panel.querySelector('.name span').textContent = title;
  select.setAttribute('aria-label', 'Change ' + title + ' view');
  for (const [key, name] of Object.entries(views)) select.add(new Option(name, key));
  const layout = document.createElement('optgroup');
  layout.label = 'Workspace';
  layout.append(new Option('Reset layout', 'reset'));
  select.append(layout);
  select.onchange = () => {
    if (select.value === 'reset') {
      resetLayout();
      hint('Layout restored');
      return;
    }
    changeView(panel.parentElement, select.value);
  };
  panel.onpointerdown = () => activate(panel);
  panel.querySelector('.badge').ondblclick = panel.querySelector('.maximize').onclick = () => {
    panel.parentElement.classList.toggle('max');
    updateHeaders();
  };
  spare.append(panel);
}

for (const template of all('template[data-plot]')) {
  const id = template.dataset.plot;
  const el = body(id);
  el.classList.add('plot');
  el.innerHTML = '<div class="surface"><canvas aria-label="' + views[id] + '"></canvas></div>';
  panels[id].querySelector('.maximize').before(template.content);
}
for (const template of all('template[data-body]')) {
  body(template.dataset.body).append(template.content);
}
const plots = all('template[data-plot]').map((template) => template.dataset.plot);
const splits = all('.split');
for (const group of splits) {
  const divider = document.createElement('div'),
    vertical = group.classList.contains('vertical');
  divider.className = 'divider';
  group.firstElementChild.after(divider);
  group.dataset.size = group.style.getPropertyValue('--first');
  divider.title = 'Drag to resize · Double-click to reset';
  divider.ondblclick = () => group.style.setProperty('--first', group.dataset.size);
  divider.onpointerdown = (e) => {
    e.preventDefault();
    divider.setPointerCapture(e.pointerId);
    divider.classList.add('moving');
    const [a, b] = group.dataset.min.split(',').map(Number);
    divider.onpointermove = (ev) => {
      const box = group.getBoundingClientRect(),
        size = vertical ? box.height : box.width;
      const distance = vertical ? ev.clientY - box.top : ev.clientX - box.left;
      group.style.setProperty(
        '--first',
        'clamp(' + a + 'px,' + (100 * distance) / size + '%,calc(100% - ' + b + 'px))',
      );
    };
    divider.onlostpointercapture = () => {
      divider.onpointermove = null;
      divider.classList.remove('moving');
    };
  };
}
// Each tab owns the split sizes and pane assignments. Trace and device state stay shared.
const baseViews = slots.map((slot) => slot.dataset.view);
const baseSizes = splits.map((group) => group.dataset.size);

function preset(name, focus, changes = {}, stackSize) {
  const sizes = baseSizes.slice();
  if (stackSize) sizes[splits.indexOf($('#frequencyStack'))] = stackSize;
  const panes = baseViews.map((id) => (id in changes ? changes[id] : id));
  return { name, initial: { panes, sizes, focus } };
}
const layouts = [
  preset('Compare', 'magnitude'),
  preset('Transfer', 'magnitude', { project: null, inspector: null, history: null }),
  preset(
    'Impulse',
    'impulse',
    {
      magnitude: 'impulse',
      phase: null,
      history: 'magnitude',
      transport: null,
      transfer: null,
      impulse: null,
    },
    '60%',
  ),
  preset(
    'Spectrum',
    'rta',
    { project: null, inspector: null, magnitude: 'rta', phase: null, impulse: 'project' },
    '47%',
  ),
];
let current = layouts[0];

function snapshot() {
  return {
    panes: slots.map((slot) => slot.firstElementChild?.id),
    sizes: splits.map((group) => group.style.getPropertyValue('--first')),
    focus: $('.panel.active').id,
    folded: $('#frequencyStack').classList.contains('strip'),
  };
}

function applyLayout({ panes, sizes, focus, folded }) {
  for (const panel of Object.values(panels)) spare.append(panel);
  slots.forEach((slot, i) => {
    slot.classList.remove('max');
    slot.hidden = !panes[i];
    if (panes[i]) slot.append(panels[panes[i]]);
  });
  // Collapse empty branches from the leaves up, keeping the remaining splitters draggable.
  for (let i = splits.length - 1; i >= 0; i--) {
    const group = splits[i],
      a = group.firstElementChild,
      b = group.lastElementChild;
    group.hidden = a.hidden && b.hidden;
    group.classList.toggle('single', a.hidden || b.hidden);
    group.style.setProperty('--first', sizes[i]);
    group.dataset.size = current.initial.sizes[i];
  }
  foldHistory(folded);
  activate(panels[focus]);
  updateHeaders();
}

function resetLayout() {
  applyLayout(current.initial);
}
for (const grip of all('.grip,.badge')) {
  grip.onpointerdown = (e) => {
    const slot = grip.closest('.slot');
    if (slot.classList.contains('max')) return;
    grip.setPointerCapture(e.pointerId);
    let target;
    grip.onpointermove = (ev) => {
      target?.classList.remove('target');
      target = document.elementFromPoint(ev.clientX, ev.clientY)?.closest('.slot');
      if (target === slot) target = null;
      target?.classList.add('target');
    };
    grip.onpointerup = () => {
      target?.classList.remove('target');
      if (target) changeView(target, slot.firstElementChild.id);
    };
    grip.onlostpointercapture = () => {
      target?.classList.remove('target');
      grip.onpointermove = null;
    };
  };
}
