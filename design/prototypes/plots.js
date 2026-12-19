// Shared canvas renderer for the five plot types.

function plotBounds(h, id) {
  const top = id === 'history' ? 20 : 0;
  return { top, height: h - top };
}
const frequencyTicks = [10, 100, 1000, 10000]
  .flatMap((base) => [1, 2, 3, 4, 5, 6, 7, 8, 9].map((n) => n * base))
  .filter((f) => f >= 20 && f <= 20000);
const majorFrequencies = new Set([20, 50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000]);
const axes = {
  label: styles.getPropertyValue('--caption'),
  zero: styles.getPropertyValue('--outline'),
  row: styles.getPropertyValue('--line'),
  column: styles.getPropertyValue('--bar'),
  cursor: '#e5e5e5aa',
  tag: styles.getPropertyValue('--selected'),
  text: styles.getPropertyValue('--active'),
};
const plotFont = '10.5px ' + styles.getPropertyValue('--ui');

function draw(id, panel = panels[id]) {
  const canvas = panel.querySelector('.surface canvas'),
    w = canvas.clientWidth,
    h = canvas.clientHeight;
  if (!w || h < 35) return;
  const scale = devicePixelRatio || 1,
    c = canvas.getContext('2d');
  if (canvas.width !== round(w * scale) || canvas.height !== round(h * scale)) {
    canvas.width = round(w * scale);
    canvas.height = round(h * scale);
  }
  c.setTransform(scale, 0, 0, scale, 0, 0);
  c.clearRect(0, 0, w, h);
  c.font = plotFont;
  c.textBaseline = 'middle';
  c.fontKerning = 'none';
  const { top, height } = plotBounds(h, id);
  const X = (u) => u * w;
  const ir = id === 'impulse',
    history = id === 'history',
    mag = id === 'magnitude',
    rta = id === 'rta';
  const showCoh = mag && panel.querySelector('#coh').getAttribute('aria-pressed') === 'true';
  const limit = id === 'phase' ? +panel.querySelector('#wrap').value : wrap;
  const inset = w * toPlot(0);
  const line = (x, y, a, b, color) => {
    c.strokeStyle = color;
    c.lineWidth = 1;
    c.beginPath();
    c.moveTo(x, y);
    c.lineTo(a, b);
    c.stroke();
  };
  // Ease the grid out underneath the overlaid title and scales.

  function gridLine(x, y, a, b, color) {
    const vertical = x === a;
    const side = !ir ? inset / w : Math.min(0.35, 56 / w);
    const start = vertical ? Math.min(0.5, (46 - top) / height) : side;
    const end = vertical ? Math.min(0.4, 32 / height) : side;
    const gradient = c.createLinearGradient(x, y, a, b);
    gradient.addColorStop(0, 'transparent');
    if (vertical) gradient.addColorStop(start * 0.4, 'transparent');
    gradient.addColorStop(start, color);
    gradient.addColorStop(1 - end, color);
    gradient.addColorStop(1, 'transparent');
    line(x, y, a, b, gradient);
  }
  const labels = [];
  const text = (s, x, y, align = 'center', color = axes.label) => labels.push({ s, x, y, align, color });
  const max = ir ? 1 : mag ? +panel.querySelector('#range').value : rta ? -18 : 360 - limit;
  const min = ir ? -1 : mag ? -max : rta ? -90 : -limit;
  const overlap = id === 'phase' ? clamp((h - 40) * 0.12, 0, 18) : 0;
  const high = !history ? 30 + overlap / 2 : top,
    low = !history && !rta ? h - 10 - overlap / 2 : h;
  const y = (v) => low - ((v - min) / (max - min)) * (low - high);
  const irView = ir ? impulseView(panel.querySelector('#duration')) : null;
  const duration = irView?.duration;
  const marker = X(toPlot(cursor));
  if (history) {
    const first = index(round(back * fps)),
      count = span * fps,
      n = Math.min(rows - first, count);
    c.drawImage(tape, 0, first, bins, n, 0, top, w, (height * n) / count);
    if (n < count)
      c.drawImage(
        tape,
        0,
        0,
        bins,
        count - n,
        0,
        top + (height * n) / count,
        w,
        (height * (count - n)) / count,
      );
  }
  const available = h - 40;
  let ticks = available < 76 ? 2 : 4;
  if (history) ticks = available < 100 ? 2 : 5;
  if ((mag || rta) && available > 160) ticks = 6;
  for (let i = 0; i <= ticks; i++) {
    const t = i / ticks,
      v = max - t * (max - min),
      p = round(high + t * (low - high)) + 0.5;
    if (i > 0 && i < ticks)
      gridLine(0, p, w, p, history ? '#dceaff33' : Math.abs(v) < 0.001 ? axes.zero : axes.row);
    const label = history
      ? back + t * span === 0
        ? held || paused || !generated
          ? '0s'
          : 'Now'
        : '−' + round(back + t * span) + 's'
      : ir
        ? signed(v, ticks === 4 ? 1 : 0)
        : round(v) + (id === 'phase' ? '°' : '');
    const labelY = clamp(p, 30, h - 10);
    text(label, 8, labelY, 'left');
    if (showCoh && w >= 340 && i % (ticks === 6 ? 2 : 1) === 0)
      text(round(100 - 100 * t) + '%', w - 8, labelY, 'right', '#eabb68');
  }
  const cursorLabel = format(cursor),
    half = c.measureText(cursorLabel).width / 2 + 4;
  const cx = clamp(marker, half + 1, w - half - 1);
  const endLabelWidth = !ir ? c.measureText('20k').width / 2 : 0;
  let last = -100;
  const axisTicks = !ir
    ? frequencyTicks
    : irView.relative
      ? [0, 2, 4, 6]
      : [0, 0.25, 0.5, 0.75, 1].map((f) => f * duration);
  for (const f of axisTicks) {
    const x = round(X(ir ? (f - irView.start) / duration : toPlot(position(f)))) + 0.5;
    const major = !ir && majorFrequencies.has(f);
    if (x > 1 && x < w && (ir || major || minorGrid.checked))
      gridLine(x, top, x, h, history ? '#bec9ff21' : major ? axes.row : axes.column);
    if (!ir && !major) continue;
    if (irView?.relative && f === 0) {
      text('Ref', x, h - 9, 'center', '#f4ce81');
      last = x + 9;
      continue;
    }
    const name = ir ? f + (f === axisTicks.at(-1) ? ' ms' : '') : f >= 1000 ? f / 1000 + 'k' : String(f);
    const a = c.measureText(name).width / 2;
    const tx = Math.min(x, w - a - 8);
    if (ir && tx - a < 39) continue;
    if (!ir && f < 20000 && tx + a + 10 > w - inset - endLabelWidth) continue;
    if (tx - a < last + (ir ? 7 : 10) || (!ir && Math.abs(cx - tx) < half + a + 4)) continue;
    text(name, tx, h - 9);
    last = tx + a;
  }
  c.save();
  c.beginPath();
  c.rect(0, top, w, height);
  c.clip();
  const markers = [];

  function curve(fn, color, weight = 1.3, trace = null) {
    const path = new Path2D(),
      period = low - high;
    const dash = 2,
      gap = 2;
    c.lineWidth = weight;
    c.strokeStyle = color;
    let previous;
    const steps = w * 2 * (ir ? 1 : dataEnd);
    for (let i = 0; i <= steps; i++) {
      const x = i / 2,
        t = i / (2 * w),
        u = ir ? t : fromPlot(t),
        Y = fn(u);
      // Anchor gaps to plot x so a changing slope never shifts the dash pattern.
      const skip = trace && u >= 0 && u <= 1 && (x - 0.5) % (dash + gap) >= dash && lowCoherence(u, trace);
      if (!i || skip) path.moveTo(x, Y);
      else if (overlap && Math.abs(Y - previous) > period / 2) {
        // Continue both ends across the wrap without connecting them vertically.
        const shift = Math.sign(Y - previous) * period;
        path.lineTo(x, Y - shift);
        path.moveTo(x - 0.5, previous + shift);
        path.lineTo(x, Y);
      } else if (id === 'phase' && Math.abs(Y - previous) > height * 0.6) path.moveTo(x, Y);
      else path.lineTo(x, Y);
      previous = Y;
    }
    if (overlap) {
      const wrapped = new Path2D(path);
      for (const shift of [-period, period]) wrapped.addPath(path, new DOMMatrix().translate(0, shift));
      c.stroke(wrapped);
    } else c.stroke(path);
    if (!ir && hasData(cursor)) markers.push([fn(cursor), color]);
  }
  if (history) {
    if (held) {
      const sy = top + ((age - back) / span) * height;
      line(0, sy, w, sy, '#ffe9cc');
    }
  } else if (ir) {
    drawWindow(c, w, h, irView, panel);
    const pulse = (t) =>
      cos(t * 20) * exp(t < 0 ? 27 * t : -2 * t) + (t > 0 ? 0.16 * sin(47 * t) * exp(-t * 0.54) : 0);
    for (const trace of irView.traces) {
      const t0 = irView.peak(trace);
      const angle = trace.angle / 90;
      curve(
        (u) => {
          const t = u * duration - t0;
          const reflections = 0.24 * pulse(t - 2.7 - angle) - 0.14 * pulse(t - 5.3 + angle);
          return y((1 - 0.22 * angle) * (0.95 * pulse(t) + reflections + 0.01 * sin(t * 181)));
        },
        trace.color,
        trace === selected ? 1.3 : 1.1,
      );
    }
  } else if (rta) {
    const n = round(+panel.querySelector('#band').value * 10 * frequencySpan);
    const row = plotData();
    c.beginPath();
    c.lineWidth = 1.6;
    c.lineJoin = 'round';
    c.strokeStyle = traceColors.signal;
    let connected = false;
    for (let i = 0; i < n * dataEnd; i++) {
      let sum = 0;
      const start = Math.floor((i * bins) / n),
        end = Math.min(dataBins, Math.floor(((i + 1) * bins) / n));
      for (let j = start; j < end; j++) sum += row[j];
      const db = sum / (end - start);
      if (!Number.isFinite(db)) {
        connected = false;
        continue;
      }
      const x = X((i / n + Math.min((i + 1) / n, dataEnd)) / 2);
      if (connected) c.lineTo(x, y(db));
      else c.moveTo(x, y(db));
      connected = true;
    }
    c.stroke();
  } else {
    if (showCoh) curve((u) => low - (low - high) * quality(u, selected), '#eabb68', 1.1);
    const value = mag ? magnitude : (u, m) => phase(u, m, limit);
    for (const m of [...shown].sort((a, b) => (a === selected) - (b === selected))) {
      curve((u) => y(value(u, m)), m.color, m === selected ? 1.8 : 1.35, m);
    }
  }
  const drawCursor = () => {
    c.setLineDash([3, 3]);
    line(marker, top, marker, h, axes.cursor);
  };
  if (ir) {
    const peak = X(irView.peak(selected) / duration);
    if (peak <= w) line(peak, top, peak, h, '#dadff090');
  }
  // Fade the grid, traces and guides. Phase wraps inside the canvas.
  const start = overlap ? high - overlap : top,
    end = overlap ? low + overlap : h;
  const fade = (gradient, length, inset, reach, rightInset = inset) => {
    const full = Math.min(0.24, reach / length);
    for (const at of [0, 1]) {
      const edge = Math.min(0.08, (at ? rightInset : inset) / length);
      const direction = at === 0 ? 1 : -1;
      gradient.addColorStop(at + direction * edge, 'transparent');
      gradient.addColorStop(at + direction * (edge + 0.3 * (full - edge)), '#0002');
      gradient.addColorStop(at + direction * full, '#000');
    }
    c.fillStyle = gradient;
    c.fillRect(0, 0, w, h);
  };
  c.globalCompositeOperation = 'destination-in';
  const sideInset = !ir ? 1 : 6;
  const blankRight = !ir ? w * (1 - dataEnd) : 0;
  fade(c.createLinearGradient(0, 0, w, 0), w, sideInset, !ir ? inset : 42, Math.max(sideInset, blankRight));
  if (!ir) {
    // Keep the cursor visible through the horizontal fade.
    c.globalCompositeOperation = 'source-over';
    drawCursor();
    c.globalCompositeOperation = 'destination-in';
  }
  if (end > start)
    fade(
      c.createLinearGradient(0, start, 0, end),
      end - start,
      overlap || history ? 1 : 7,
      overlap ? overlap + 4 : history ? 14 : 28,
    );
  c.globalCompositeOperation = 'source-over';
  for (const [py, color] of markers) {
    c.fillStyle = color;
    c.beginPath();
    c.arc(marker, py, 3.2, 0, PI * 2);
    c.fill();
  }
  c.restore();
  c.lineWidth = 3;
  c.lineJoin = 'round';
  c.strokeStyle = '#171718eb';
  for (const { s, x, y, align, color } of labels) {
    if (!ir && y > h - 21 && align !== 'center') {
      const size = c.measureText(s).width;
      if (Math.abs(cx - x) < half + size) continue;
      if (8 + size + 4 + (align === 'left' ? c.measureText('20').width / 2 : endLabelWidth) > inset) continue;
    }
    c.textAlign = align;
    c.fillStyle = color;
    c.strokeText(s, x, y);
    c.fillText(s, x, y);
  }
  if (!ir) {
    c.fillStyle = axes.tag;
    c.beginPath();
    c.roundRect(cx - half, h - 19, half * 2, 18, 3);
    c.fill();
    c.textAlign = 'center';
    c.fillStyle = axes.text;
    c.fillText(cursorLabel, cx, h - 9);
  }
}
const minorGrid = $('#minorGrid');
function setupPlotControls() {
  for (const id of plots) {
    const canvas = body(id).querySelector('canvas');

    function locate(e) {
      const { top, height } = plotBounds(canvas.clientHeight, id);
      cursor = fromPlot(clamp(e.offsetX / canvas.clientWidth, 0, 1));
      if (id === 'history' && held) age = back + span * clamp((e.offsetY - top) / height, 0, 1);
    }
    if (id === 'impulse') {
      canvas.onclick = () => {
        hint('Peak arrival · ' + selected.arrival.toFixed(2) + ' ms');
      };
      continue;
    }
    canvas.onpointermove = (e) => {
      if (!pinned) {
        locate(e);
        paint();
      }
    };
    canvas.onclick = (e) => {
      if (id === 'history' && !held) {
        seek(0);
        pinned = false;
      }
      locate(e);
      pinned = !pinned;
      hint(pinned ? 'Cursor pinned · Click a plot to release' : 'Move across plots to inspect');
      paint();
    };
  }
  $('#history canvas').title = 'Scroll through the last 60 seconds · Click to pin a slice';
  minorGrid.onchange = paint;
  $('#coh').onclick = () => {
    coh = !coh;
    $('#showCoh').checked = coh;
    $('#coh').setAttribute('aria-pressed', coh);
    paint();
  };
  for (const id of ['range', 'wrap', 'band']) $('#' + id).onchange = paint;
}
