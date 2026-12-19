// Window offsets are relative to A's reference, independently of display zoom.
const offsets = [-0.8, 4];
const windowLength = () => offsets[1] - offsets[0];

function impulseView(menu = $('#duration')) {
  const relative = menu.value === 'ref';
  const duration = relative ? 9 : parseInt(menu.value);
  const start = relative ? -1.5 : 0;
  const ref = relative ? 0 : selected.delay;
  const peak = (m) => m.arrival - (relative ? m.delay : 0) - start;
  return { relative, duration, start, ref, peak, traces: second ? [second, selected] : [selected] };
}

function fitImpulse() {
  const view = impulseView();
  if (view.traces.some((m) => view.peak(m) < 0 || view.peak(m) >= view.duration)) {
    $('#duration').value = Math.max(...view.traces.map((m) => m.arrival)) < 12 ? '12 ms' : '24 ms';
    hint('Impulse view extended to include the selected peaks');
  }
}

function setupImpulse() {
  const menu = $('#duration');
  $('#impulse .name').insertAdjacentHTML('afterend', '<span id="impulseKeys"></span>');

  menu.title = 'Ref zoom aligns A and B to their own reference delays. Fixed durations show absolute time.';
  menu.onchange = () => {
    fitImpulse();
    paint();
  };
  const surface = $('#impulse .surface');
  for (const [i, name] of ['start', 'end'].entries()) {
    const handle = document.createElement('button');
    handle.className = 'window-edge';
    handle.setAttribute('role', 'slider');
    handle.setAttribute('aria-label', 'Window ' + name + ' relative to A');
    handle.title = 'Drag window ' + name + ' · Double-click to reset';

    function move(offset) {
      const min = +handle.getAttribute('aria-valuemin'),
        max = +handle.getAttribute('aria-valuemax');
      offsets[i] = clamp(round(offset * 100) / 100, min, max);
      draw('impulse');
    }
    handle.onpointerdown = (e) => {
      handle.setPointerCapture(e.pointerId);
      const view = impulseView(),
        rect = surface.getBoundingClientRect();
      handle.onpointermove = (ev) =>
        move(view.start - view.ref + ((ev.clientX - rect.left) * view.duration) / rect.width);
    };
    handle.onlostpointercapture = () => {
      handle.onpointermove = null;
    };
    handle.onkeydown = (e) => {
      if (!['ArrowLeft', 'ArrowRight'].includes(e.key)) return;
      e.preventDefault();
      move(offsets[i] + (e.key === 'ArrowRight' ? 0.05 : -0.05));
    };
    handle.ondblclick = () => move(i === 0 ? -0.8 : 4);
    surface.append(handle);
  }
  body('impulse').insertAdjacentHTML(
    'beforeend',
    `
   <div class="window-readout"><span id="windowRange"></span><span id="windowLabel"></span></div>`,
  );
}

function drawWindow(c, w, h, view, panel) {
  const { start, duration, ref } = view;
  const x = (t) => ((t - start) / duration) * w;
  const left = x(ref + offsets[0]),
    right = x(ref + offsets[1]);
  c.save();
  c.fillStyle = '#87b7df12';
  c.fillRect(left, 20, right - left, h - 20);
  panel.querySelectorAll('.window-edge').forEach((handle, i) => {
    const min = i ? offsets[0] + 0.25 : Math.min(start - ref, offsets[0]);
    const max = i ? Math.max(start + duration - ref, offsets[1]) : offsets[1] - 0.25;
    handle.style.left = clamp(i ? right : left, 6, w - 6) + 'px';
    handle.setAttribute('aria-valuemin', min);
    handle.setAttribute('aria-valuemax', max);
    handle.setAttribute('aria-valuenow', offsets[i]);
    handle.setAttribute('aria-valuetext', signed(offsets[i], 2) + ' ms');
  });
  c.lineWidth = 1;
  c.setLineDash([3, 3]);
  c.strokeStyle = '#f4ce81';
  c.beginPath();
  c.moveTo(x(ref), 20);
  c.lineTo(x(ref), h);
  c.stroke();
  c.restore();
  const reference = 'Ref ' + selected.delay.toFixed(2) + ' ms';
  panel.querySelector('#windowLabel').textContent = reference;
  panel.querySelector('#windowRange').textContent =
    'Window ' +
    signed(offsets[0], 2) +
    ' → ' +
    signed(offsets[1], 2) +
    ' ms (' +
    windowLength().toFixed(2) +
    ')';
  panel.querySelector('#windowRange').title =
    'A · ' +
    reference +
    ' · Drag either edge to adjust the Impulse window. Magnitude and Phase remain ungated.';
}
