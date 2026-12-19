// Contextual docking experiment. A tile owns its identity and plot settings.
// Each internal node is a resizable divider between two tiles or groups of tiles.
(() => {
  const workspace = $('#workspace');
  const css = document.createElement('link');
  css.rel = 'stylesheet';
  css.href = 'docking.css';
  document.head.append(css);
  document.body.classList.add('dock-prototype');
  const element = (tag, cls, html = '') => {
    const el = document.createElement(tag);
    el.className = cls;
    el.innerHTML = html;
    return el;
  };
  const glyph = (path) => `<svg viewBox="0 0 16 16" aria-hidden="true"><path d="${path}"/></svg>`;
  const cross = glyph('M4 4l8 8m0-8-8 8');
  const bar = element(
    'div',
    'layout-actions',
    `
    <button data-undo title="Undo layout change (⌘/Ctrl Z)">Undo</button>
    <button data-reset title="Restore this layout">Reset</button>`,
  );
  const layer = element('div', 'dock-layer');
  layer.hidden = true;
  document.body.append(layer, bar);

  const command = (name) => [...$('#commands').children].find((b) => b.textContent === name);
  command('Maximize / restore pane').onclick = () => {
    $('#projectMenu').click();
    toggleZoom(state.focus);
  };
  command('Workspace controls').onclick = () => {
    $('#projectMenu').click();
    hint('Drag to dock · Double-click a header to maximize · Right-click for tile actions');
  };
  $('footer span').innerHTML = '<kbd>Drag</kbd> Dock tile';
  $('footer span:nth-of-type(2)').innerHTML = '<kbd>Alt-drag</kbd> Copy tile';

  let next = 0;
  const tile = (type, options = {}) => ({ key: ++next, type, options });
  const branch = (axis, ratio, a, b) => (a && b ? { axis, ratio, a, b } : a || b);
  const items = (node) => (!node ? [] : node.axis ? [...items(node.a), ...items(node.b)] : [node]);

  // Import the reference presets, then keep each layout's tree independent.
  function initial(preset) {
    function convert(node) {
      if (node.classList.contains('slot')) {
        const type = preset.panes[slots.indexOf(node)];
        return type && tile(type);
      }
      const size = preset.sizes[splits.indexOf(node)];
      return branch(
        node.classList.contains('vertical') ? 'y' : 'x',
        size,
        convert(node.firstElementChild),
        convert(node.lastElementChild),
      );
    }
    const root = convert(workspace);
    return { root, focus: items(root).find((t) => t.type === preset.focus).key };
  }
  for (const layout of layouts) layout.initial = initial(layout.initial);
  let state, zoom, drag;
  const slotsByKey = new Map(),
    frames = new Map();
  const panelFor = (key) => frames.get(key)?.panel;
  const undoStack = () => (current.undo ??= []);
  const updateUndo = () => (bar.querySelector('[data-undo]').disabled = !undoStack().length);
  function remember(step = snapshot()) {
    undoStack().push(step);
    if (undoStack().length > 40) undoStack().shift();
    updateUndo();
  }
  function undo() {
    const step = undoStack().pop();
    if (!step) return;
    if (step.setting) {
      const t = items(state.root).find((t) => t.key === step.key);
      t.options[step.setting] = step.previous;
      render();
    } else applyLayout(step);
  }
  bar.querySelector('[data-undo]').onclick = undo;
  bar.querySelector('[data-reset]').onclick = () => resetLayout();
  function saveSettings() {
    for (const t of items(state.root)) {
      const panel = panelFor(t.key);
      if (!panel) continue;
      for (const field of panel.querySelectorAll('#range,#wrap,#band,#duration'))
        t.options[field.id] = field.value;
      const button = panel.querySelector('#coh');
      if (button) t.options.coh = button.getAttribute('aria-pressed') === 'true';
    }
  }
  snapshot = () => {
    saveSettings();
    return structuredClone(state);
  };
  applyLayout = (data) => {
    zoom = null;
    state = structuredClone(data);
    render();
  };
  resetLayout = () => {
    remember();
    applyLayout(current.initial);
  };
  command('Reset layout').onclick = () => {
    $('#projectMenu').click();
    resetLayout();
  };
  activate = (panel) => {
    const key = Number(panel.dataset.key);
    if (!slotsByKey.has(key)) return;
    state.focus = key;
    for (const [k, frame] of frames) frame.panel.classList.toggle('active', k === key);
    $('#activeName').textContent = views[panel.id];
  };
  function toggleZoom(key) {
    const slot = slotsByKey.get(key);
    if (!slot) return;
    activate(panelFor(key));
    zoom = zoom ? null : key;
    slot.classList.toggle('max', !!zoom);
    updateHeaders();
    arrange();
  }
  updateHeaders = () => {
    // The workspace Escape shortcut also restores a maximized tile.
    if (zoom && !$('.slot.max')) {
      zoom = null;
      arrange();
    }
    $('footer span').innerHTML = zoom ? '<kbd>Esc</kbd> Restore tile' : '<kbd>Drag</kbd> Dock tile';
    $('footer span:nth-of-type(2)').hidden = !!zoom;
  };
  changeView = (slot, type) => {
    const key = Number(slot.dataset.key);
    const t = items(state.root).find((t) => t.key === key);
    if (!t || t.type === type) return;
    remember();
    Object.assign(t, { type, options: {} });
    state.focus = key;
    render();
  };
  // The lifted tile's parent disappears. Keep the correspondence between
  // the dividers on screen and the surviving splits used to preview drops.
  function without(node, key, surviving) {
    if (!node.axis) return node.key === key ? null : node;
    const a = without(node.a, key, surviving),
      b = without(node.b, key, surviving);
    if (!a || !b) return a || b;
    const result = a === node.a && b === node.b ? node : { ...node, a, b };
    surviving?.set(node, result);
    return result;
  }
  function replace(node, target, make) {
    if (node === target) return make(node);
    if (!node.axis) return node;
    const a = replace(node.a, target, make),
      b = replace(node.b, target, make);
    return a === node.a && b === node.b ? node : { ...node, a, b };
  }
  function close(key) {
    remember();
    zoom = null;
    state.root = without(state.root, key);
    state.focus = items(state.root)[0]?.key;
    render();
  }

  const alongX = (side) => side === 'left' || side === 'right';
  const before = (side) => side === 'left' || side === 'top';
  function split(node, item, side, fraction = 0.5) {
    const axis = alongX(side) ? 'x' : 'y';
    return before(side) ? branch(axis, fraction, item, node) : branch(axis, 1 - fraction, node, item);
  }
  // Reserve a strip between the two whole subtrees, preserving their relative
  // share of the remaining space. This also handles T-junctions and stacked plots.
  function insert(divider, item) {
    const { node, length, first } = divider;
    const share = first / length;
    const span = Math.min(length / 3, first, length - first, node.axis === 'x' ? 310 : 235);
    const left = (length - span - gap) * share;
    return branch(
      node.axis,
      left / length,
      node.a,
      branch(node.axis, span / (length - left - gap), item, node.b),
    );
  }
  // A | (B | C) and (A | B) | C produce the same columns. Ignore split sizes
  // and same-axis nesting, but preserve tile identities and changes of axis.
  function arrangement(node, parentAxis) {
    if (!node.axis) return String(node.key);
    const children = arrangement(node.a, node.axis) + ',' + arrangement(node.b, node.axis);
    return node.axis === parentAxis ? children : node.axis + '(' + children + ')';
  }

  function prepareDrag(copy) {
    drag.copy = copy;
    drag.moving = copy ? drag.clone : drag.t;
    const surviving = new Map();
    drag.base = copy ? state.root : without(state.root, drag.t.key, surviving);
    const dividers = new Map(measure(drag.base).dividers.map((d) => [d.node, d]));

    // Prefer a workspace rail, then a divider rail, then a tile-only split.
    // Compute the outcomes once per lift (or change of the copy modifier).
    drag.outer = new Map();
    drag.shared = new Map();
    drag.reserved = new Set([arrangement(state.root)]);
    for (const side of sides) {
      const root = split(drag.base, drag.moving, side, 0.26);
      drag.outer.set(side, root);
      drag.reserved.add(arrangement(root));
    }
    for (const edge of layoutBounds.dividers) {
      const divider = dividers.get(copy ? edge.node : surviving.get(edge.node));
      if (!divider) continue;
      const root = replace(drag.base, divider.node, () => insert(divider, drag.moving));
      const key = arrangement(root);
      if (drag.reserved.has(key)) continue;
      drag.reserved.add(key);
      drag.shared.set(edge, root);
    }
    drag.over = null;
    rebuildTargets(null);
  }
  function duplicate(t, side) {
    remember();
    const copy = tile(t.type, { ...t.options });
    state.root = replace(state.root, t, (node) => split(node, copy, side));
    state.focus = copy.key;
    zoom = null;
    render();
  }
  // Compute both the live layout and the actual post-drop preview with the same geometry.
  const gap = 3;
  function measure(root) {
    const boxes = new Map(),
      dividers = [];
    const metrics = getComputedStyle(document.documentElement);
    const token = (name) => parseFloat(metrics.getPropertyValue('--' + name));
    function preferred(size, length) {
      if (typeof size === 'number') return size * length;
      if (size.endsWith('%')) return (parseFloat(size) * length) / 100;
      if (size.startsWith('clamp')) return clamp(innerWidth * 0.18, 224, 290);
      if (size.includes('inspector')) return Math.min(390, length - token('inspector-height'));
      if (size.includes('live')) return token('live-height');
      if (size.includes('transfer')) return token('transfer-height');
      return length - clamp(innerWidth * 0.2, 249, 310);
    }
    function visit(node, x, y, w, h, edges) {
      if (!node) return;
      if (!node.axis) {
        boxes.set(node.key, { x, y, w, h, tile: node, edges });
        return;
      }
      const horizontal = node.axis === 'x',
        length = (horizontal ? w : h) - gap;
      const min = Math.min(horizontal ? 152 : 68, length / 2);
      const n = Math.round(clamp(preferred(node.ratio, length), min, length - min));
      const divider = {
        node,
        length,
        first: n,
        min,
        x,
        y,
        rect: horizontal ? [x + n, y, gap, h] : [x, y + n, w, gap],
      };
      dividers.push(divider);
      // The most recent split on a side is exactly the shared edge of this leaf.
      if (horizontal) {
        visit(node.a, x, y, n, h, { ...edges, right: divider });
        visit(node.b, x + n + gap, y, length - n, h, { ...edges, left: divider });
      } else {
        visit(node.a, x, y, w, n, { ...edges, bottom: divider });
        visit(node.b, x, y + n + gap, w, length - n, { ...edges, top: divider });
      }
    }
    visit(root, 0, 0, workspace.clientWidth, workspace.clientHeight, {});
    return { boxes, dividers };
  }
  function positionBox(el, x, y, w, h) {
    Object.assign(el.style, { left: x + 'px', top: y + 'px', width: w + 'px', height: h + 'px' });
  }
  let layoutBounds;
  function arrange() {
    layoutBounds = measure(state.root);
    for (const [key, box] of layoutBounds.boxes) {
      const slot = slotsByKey.get(key);
      if (zoom === key) slot.removeAttribute('style');
      else positionBox(slot, box.x, box.y, box.w, box.h);
    }
    const dividers = workspace.querySelectorAll('.divider');
    layoutBounds.dividers.forEach(({ rect }, i) => positionBox(dividers[i], ...rect));
  }
  function makeDivider(index) {
    const divider = element('div', 'divider');
    const info = () => layoutBounds.dividers[index];
    divider.classList.toggle('horizontal', info().node.axis === 'y');
    divider.title = 'Drag to resize · Double-click for equal sizes';
    divider.ondblclick = () => {
      remember();
      info().node.ratio = 0.5;
      arrange();
    };
    divider.onpointerdown = (e) => {
      if (e.button) return;
      divider.setPointerCapture(e.pointerId);
      divider.classList.add('moving');
      let saved = false;
      divider.onpointermove = (ev) => {
        if (!saved) remember();
        saved = true;
        const { node, length, min, x, y } = info();
        const rect = workspace.getBoundingClientRect();
        const distance = node.axis === 'x' ? ev.clientX - rect.left - x : ev.clientY - rect.top - y;
        node.ratio = clamp(distance, min, length - min) / length;
        arrange();
      };
      divider.onlostpointercapture = () => {
        divider.onpointermove = null;
        divider.classList.remove('moving');
      };
    };
    return divider;
  }

  // Only repeats need their own DOM scope. Shadow roots keep the original
  // templates' IDs, label associations and CSS local to each copy.
  function repeatView(slot, type) {
    const source = panels[type];
    const host = element('div', 'repeat-view');
    const shadow = host.attachShadow({ mode: 'open' });
    const panel = source.cloneNode(true);
    const sheet = $('link[href="compare.css"]').cloneNode();
    shadow.append(sheet, css.cloneNode(), panel);
    slot.append(host);
    const local = (s) => panel.querySelector(s),
      shared = (s) => source.querySelector(s);
    const events = [];
    let revision = -1;
    const plot = plots.includes(type);
    const canvas = local('.surface canvas');
    if (plot) {
      const original = shared('.surface canvas');
      canvas.onpointermove = (e) => {
        if (pinned || type === 'impulse') return;
        cursor = fromPlot(clamp(e.offsetX / canvas.clientWidth, 0, 1));
        paint();
      };
      canvas.onclick = (e) => {
        if (type === 'impulse') return original.click();
        cursor = fromPlot(clamp(e.offsetX / canvas.clientWidth, 0, 1));
        if (type === 'history' && !held) {
          seek(0);
          pinned = false;
        }
        pinned = !pinned;
        paint();
      };
      if (type === 'history')
        canvas.onwheel = (e) => {
          e.preventDefault();
          original.dispatchEvent(new WheelEvent('wheel', e));
        };
      for (const select of panel.querySelectorAll('#range,#wrap,#duration,#band'))
        select.onchange = () => paint();
      if (type === 'magnitude')
        local('#coh').onclick = () => {
          const button = local('#coh');
          button.setAttribute('aria-pressed', button.getAttribute('aria-pressed') !== 'true');
          paint();
        };
      if (type === 'impulse') {
        panel.querySelectorAll('.window-edge').forEach((handle, i) => {
          handle.onpointerdown = (e) => {
            handle.setPointerCapture(e.pointerId);
            const view = impulseView(local('#duration')),
              box = canvas.getBoundingClientRect();
            handle.onpointermove = (ev) => {
              offsets[i] = clamp(
                view.start - view.ref + ((ev.clientX - box.left) * view.duration) / box.width,
                +handle.getAttribute('aria-valuemin'),
                +handle.getAttribute('aria-valuemax'),
              );
              paint();
            };
            handle.onlostpointercapture = () => (handle.onpointermove = null);
          };
          handle.ondblclick = () => {
            offsets[i] = i ? 4 : -0.8;
            paint();
          };
        });
      }
    }
    // Project selection, generator, transfer controls and history time belong to
    // the session. Forward those actions and keep plot scales local to the tile.
    function forward(selector, event) {
      const controls = panel.querySelectorAll(selector);
      const originals = source.querySelectorAll(selector);
      controls.forEach((el, i) => {
        const orig = originals[i];
        if (!orig) return;
        el['on' + event] = (e) => {
          if (event === 'click')
            orig.dispatchEvent(new MouseEvent('click', { shiftKey: e.shiftKey, bubbles: true }));
          else {
            orig.value = el.value;
            orig.dispatchEvent(new Event(event, { bubbles: true }));
          }
        };
      });
    }
    function sync() {
      if (revision !== traceRevision) {
        revision = traceRevision;
        for (const s of ['.tree', '.trace-keys', '#impulseKeys', '#inspector .body']) {
          if (local(s))
            local(s).replaceChildren(...Array.from(shared(s).childNodes, (el) => el.cloneNode(true)));
        }
        forward('.body button:not(.window-edge),.trace-keys button', 'click');
        forward('.body select,#span,#delay', 'change');
        forward('#avg,#smooth,#output,#scrub', 'input');
        events.length = 0;
        for (const s of [
          '.badge',
          '.trace-key b',
          '#freq',
          '#coherenceA',
          '#coherenceB',
          '.trace-name + b',
          '.trace-name + b + b',
          '.delta b',
          '#liveDelay',
          '#delayUnits',
          '#offset',
          '#mic',
          '#micDB',
          '#refDB',
          '#db',
          '#age',
          '#follow',
          '#sample',
          '#pause',
          '#switch-state',
          '#rampState',
          '.coherence-key',
        ]) {
          const sources = source.querySelectorAll(s);
          panel.querySelectorAll(s).forEach((el, i) => {
            const orig = sources[i];
            events.push(() => {
              if (el.textContent !== orig.textContent) el.textContent = orig.textContent;
              el.className = orig.className;
            });
          });
        }
      }
      for (const refresh of events) refresh();
      for (const field of panel.querySelectorAll('.body input,.body select,#span')) {
        const original = shared('#' + field.id);
        if (field !== shadow.activeElement && field.value !== original.value) field.value = original.value;
        if (field.id === 'scrub') field.max = original.max;
      }
      if (type === 'transfer' || type === 'transport') {
        for (const id of ['micMeter', 'refMeter', 'noise', 'pause']) {
          const el = local('#' + id),
            orig = shared('#' + id);
          if (!el) continue;
          el.style.cssText = orig.style.cssText;
          if (id === 'noise') el.setAttribute('aria-checked', orig.getAttribute('aria-checked'));
          if (id === 'pause') el.disabled = orig.disabled;
        }
      }
      if (local('.trace-keys')) {
        if (type === 'phase' && hasData(cursor)) {
          local('.trace-keys')
            .querySelectorAll('.trace-key b')
            .forEach((el, i) => {
              el.textContent = signed(phase(cursor, readings[i].m, +local('#wrap').value), 1) + '°';
            });
        }
        fitLegend(local('.trace-keys'));
      }
      if (plot) draw(type, panel);
      if (type === 'history') {
        local('#overview').style.cssText = shared('#overview').style.cssText;
        const src = shared('#overview canvas'),
          dest = local('#overview canvas');
        if (src.width && src.height) {
          dest.width = src.width;
          dest.height = src.height;
          dest.getContext('2d').drawImage(src, 0, 0);
        }
      }
    }
    sheet.onload = () => {
      if (host.isConnected) sync();
    };
    return { panel, sync };
  }
  let traceRevision = 0;
  const syncExisting = syncTraces,
    paintExisting = paint;
  syncTraces = () => {
    syncExisting();
    traceRevision++;
  };
  paint = () => {
    paintExisting();
    for (const frame of frames.values()) frame.sync?.();
  };
  // The menu lives above the workspace so narrow tiles and duplicate views
  // inside shadow roots never clip it or need space for its commands.
  const menu = element('div', 'popup tile-menu');
  menu.setAttribute('role', 'menu');
  menu.hidden = true;
  document.body.append(menu);
  let trigger;
  function dismissMenu(returnFocus = false) {
    if (!trigger) return;
    const button = trigger;
    trigger = null;
    button.setAttribute('aria-expanded', 'false');
    menu.hidden = true;
    if (returnFocus) button.focus({ preventScroll: true });
  }
  function showMenu(t, button, point) {
    const wasOpen = trigger === button;
    dismissMenu();
    if (wasOpen && !point) return;
    activate(panelFor(t.key));
    trigger = button;
    button.setAttribute('aria-expanded', 'true');
    menu.setAttribute('aria-label', button.getAttribute('aria-label'));
    menu.replaceChildren();
    function action(symbol, label, run) {
      const row = element('button', '', symbol + label);
      row.setAttribute('role', 'menuitem');
      row.tabIndex = -1;
      row.onclick = () => {
        dismissMenu();
        run();
        panelFor(state.focus)?.querySelector('.tile-actions').focus({ preventScroll: true });
      };
      menu.append(row);
    }
    action(icon(zoom ? 'restore' : 'expand'), zoom ? 'Restore tile' : 'Maximize tile', () =>
      toggleZoom(t.key),
    );
    menu.append(document.createElement('hr'));
    action(glyph('M2 2h12v12H2zM8 2v12'), 'Duplicate to right', () => duplicate(t, 'right'));
    action(glyph('M2 2h12v12H2zM2 8h12'), 'Duplicate below', () => duplicate(t, 'bottom'));
    menu.append(document.createElement('hr'));
    action(cross, 'Close tile', () => close(t.key));

    menu.hidden = false;
    const bounds = button.getBoundingClientRect();
    const left = point ? point.clientX : bounds.right - menu.offsetWidth;
    const top = point ? point.clientY : bounds.bottom + 2;
    const above = (point ? point.clientY : bounds.top) - menu.offsetHeight - 2;
    menu.style.left = clamp(left, 4, innerWidth - menu.offsetWidth - 4) + 'px';
    menu.style.top = Math.max(4, top + menu.offsetHeight > innerHeight - 4 ? above : top) + 'px';
    menu.firstElementChild.focus({ preventScroll: true });
  }
  function dismissOutside(event) {
    if (!trigger) return;
    const path = event.composedPath();
    if (!path.includes(menu) && !path.includes(trigger)) dismissMenu();
  }
  document.addEventListener('pointerdown', dismissOutside, true);
  document.addEventListener('focusin', dismissOutside, true);
  window.addEventListener('blur', () => dismissMenu());
  window.addEventListener('resize', () => dismissMenu());
  menu.onkeydown = (e) => {
    e.stopPropagation();
    if (e.key === 'Escape' || e.key === 'Tab') {
      if (e.key === 'Escape') e.preventDefault();
      dismissMenu(true);
      return;
    }
    const rows = [...menu.querySelectorAll('button')];
    const index = rows.indexOf(e.target);
    const next = { ArrowDown: index + 1, ArrowUp: index - 1, Home: 0, End: rows.length - 1 }[e.key];
    if (next === undefined) return;
    e.preventDefault();
    rows[(next + rows.length) % rows.length].focus();
  };

  function decorate(panel, t, slot) {
    panel.dataset.key = t.key;
    panel.onpointerdown = () => activate(panel);
    const title = panel.querySelector('.title');
    const select = title.querySelector('.name select');
    select.title = 'Change tile type';
    select.replaceChildren(...Object.entries(views).map(([v, name]) => new Option(name, v)));
    select.value = t.type;
    select.onchange = () => changeView(slot, select.value);

    const button = title.querySelector('.maximize, .tile-actions');
    button.className = 'tile-actions';
    button.innerHTML =
      '<svg aria-hidden="true" viewBox="0 0 16 16"><circle cx="3" cy="8" r="1.25"/><circle cx="8" cy="8" r="1.25"/><circle cx="13" cy="8" r="1.25"/></svg>';
    button.title = 'Tile actions';
    button.setAttribute('aria-label', views[t.type] + ' tile actions');
    button.setAttribute('aria-haspopup', 'menu');
    button.setAttribute('aria-expanded', 'false');
    button.onclick = () => showMenu(t, button);
    button.onkeydown = (e) => {
      if (e.key !== 'ArrowDown') return;
      e.preventDefault();
      showMenu(t, button);
    };
    title.oncontextmenu = (e) => {
      e.preventDefault();
      showMenu(t, button, e);
    };
    title.querySelector('.badge').ondblclick = null;
    title.ondblclick = (e) => {
      if (!e.target.closest('button,select,label,input')) toggleZoom(t.key);
    };
    title.querySelectorAll('.grip,.badge').forEach((handle) => {
      handle.title = 'Drag to dock · Alt-drag to copy · Double-click to maximize or restore';
      handle.onpointerdown = (e) => beginDrag(e, t, handle);
    });
    const recordSetting = (setting, value) => {
      const previous = t.options[setting] ?? (setting === 'coh' ? false : defaults[setting]);
      if (value === previous) return;
      remember({ key: t.key, setting, previous });
      t.options[setting] = value;
    };
    title.onchange = ({ target }) => {
      if (Object.hasOwn(defaults, target.id)) recordSetting(target.id, target.value);
    };
    title.onclick = ({ target }) => {
      const button = target.closest('#coh');
      if (button) recordSetting('coh', button.getAttribute('aria-pressed') === 'true');
    };
    for (const field of title.querySelectorAll('#range,#wrap,#duration,#band')) {
      if (t.options[field.id] !== undefined) field.value = t.options[field.id];
      else field.value = defaults[field.id];
    }
    if (t.type === 'magnitude') {
      const checked = t.options.coh ?? false;
      title.querySelector('#coh').setAttribute('aria-pressed', checked);
      if (panel === panels.magnitude) coh = $('#showCoh').checked = checked;
    }
  }
  const defaults = Object.fromEntries(
    ['range', 'wrap', 'duration', 'band'].map((id) => [id, $('#' + id).value]),
  );
  const watchCopies = new ResizeObserver((entries) => {
    for (const { target, contentRect } of entries) {
      target.classList.toggle('narrow', contentRect.width < 350);
      target.classList.toggle('low', contentRect.height < 115);
      frames.get(+target.dataset.key)?.sync?.();
    }
  });
  function render() {
    dismissMenu();
    watchCopies.disconnect();
    for (const panel of Object.values(panels)) {
      panel.classList.remove('active');
      spare.append(panel);
    }
    workspace.replaceChildren();
    workspace.className = 'dock-workspace';
    slotsByKey.clear();
    frames.clear();
    layoutBounds = measure(state.root);
    if (!state.root) {
      const empty = element(
        'div',
        'dock-empty',
        '<strong>No tiles</strong><select aria-label="Tile type"></select><button>Add a tile</button><button>Restore layout</button>',
      );
      const select = empty.querySelector('select');
      for (const [type, name] of Object.entries(views)) select.add(new Option(name, type));
      select.value = 'magnitude';
      empty.querySelector('button').onclick = () => {
        remember();
        state.root = tile(select.value);
        state.focus = state.root.key;
        render();
        panelFor(state.focus).querySelector('select').focus();
      };
      empty.lastChild.onclick = () => resetLayout();
      workspace.append(empty);
      $('#activeName').textContent = current.name;
    }
    for (const [key, { tile: t }] of layoutBounds.boxes) {
      const panel = panels[t.type];
      const slot = element('div', 'slot' + (zoom === key ? ' max' : ''));
      slot.dataset.key = key;
      slot.dataset.view = t.type;
      slotsByKey.set(key, slot);
      workspace.append(slot);
      let frame;
      if (panel.parentNode === spare) {
        slot.append(panel);
        frame = { panel };
      } else {
        frame = repeatView(slot, t.type);
        watchCopies.observe(frame.panel);
      }
      frames.set(key, frame);
      decorate(frame.panel, t, slot);
    }
    layoutBounds.dividers.forEach((_, i) => workspace.append(makeDivider(i)));
    arrange();
    if (state.root) activate(panelFor(state.focus) || frames.values().next().value.panel);
    updateHeaders();
    updateUndo();
    paint();
  }

  const sides = ['left', 'top', 'right', 'bottom'];
  const captions = { left: 'Left', right: 'Right', top: 'Above', bottom: 'Below' };
  const offsetsBySide = { left: [-1, 0], right: [1, 0], top: [0, -1], bottom: [0, 1] };
  function mark(side) {
    const rects = { left: [3, 3, 6, 14], right: [11, 3, 6, 14], top: [3, 3, 14, 6], bottom: [3, 11, 14, 6] };
    const [x, y, w, h] = rects[side];
    return `<svg viewBox="0 0 20 20"><rect x="1.5" y="1.5" width="17" height="17" rx="2"/><rect x="${x}" y="${y}" width="${w}" height="${h}" rx="1" fill="currentColor" stroke="none"/></svg>`;
  }
  function beginDrag(e, t, handle) {
    if (e.button || zoom || drag) return;
    handle.setPointerCapture(e.pointerId);
    drag = { t, handle, id: e.pointerId, x: e.clientX, y: e.clientY };
    handle.onpointermove = move;
    handle.onpointerup = (ev) => {
      if (drag?.started) move(ev);
      finish(true);
    };
    handle.onlostpointercapture = handle.onpointercancel = () => finish(false);
  }
  function finish(commit) {
    if (!drag) return;
    const { handle, id, result, started } = drag;
    drag = null;
    handle.onpointermove = handle.onpointerup = handle.onpointercancel = handle.onlostpointercapture = null;
    if (handle.hasPointerCapture(id)) handle.releasePointerCapture(id);
    if (!started) return;
    layer.hidden = true;
    layer.replaceChildren();
    document.body.classList.remove('dragging-tile');
    workspace.querySelector('.lifting')?.classList.remove('lifting');
    if (commit && result) {
      remember();
      state = result;
      render();
    }
  }
  function startOverlay() {
    saveSettings();
    drag.started = true;
    drag.clone = tile(drag.t.type, { ...drag.t.options });
    drag.rect = workspace.getBoundingClientRect();
    positionBox(layer, drag.rect.left, drag.rect.top, drag.rect.width, drag.rect.height);
    layer.innerHTML =
      '<div class="landing"></div><div class="seam-guide" hidden></div><div class="destinations"></div><div class="carry"></div>';
    layer.hidden = false;
    document.body.classList.add('dragging-tile');
    drag.source = slotsByKey.get(drag.t.key);
    drag.ghost = layer.querySelector('.carry');
    drag.preview = layer.querySelector('.landing');
    drag.guide = layer.querySelector('.seam-guide');
    drag.targets = layer.querySelector('.destinations');
    drag.options = [];
    drag.over = null;
  }

  function target(option, x, y, w, h) {
    const { kind, side } = option;
    const el = element('div', `dock-target ${kind} ${side}`, kind === 'compass' ? mark(side) : '');
    el.dataset.side = side;
    el.dataset.to = option.tile?.key ?? (kind === 'shared' ? 'divider' : 'workspace');
    positionBox(el, x - w / 2, y - h / 2, w, h);
    drag.targets.append(el);
    drag.options.push({ ...option, el, x, y, w, h });
  }

  function perimeter() {
    const { width: w, height: h } = drag.rect;
    for (const side of sides) {
      const [dx, dy] = offsetsBySide[side];
      target(
        { kind: 'outer', side, root: drag.outer.get(side) },
        w / 2 + dx * (w / 2 - 9),
        h / 2 + dy * (h / 2 - 9),
        dx ? 14 : 76,
        dy ? 14 : 76,
      );
    }
  }

  function sharedRail(side, edge, root) {
    // All tiles touching this split share the same target, including at a T-junction.
    const [x, y, w, h] = edge.rect;
    const vertical = alongX(side);
    const length = Math.min(56, (vertical ? h : w) * 0.55);
    target(
      { kind: 'shared', side, edge, root },
      x + w / 2,
      y + h / 2,
      vertical ? 26 : length,
      vertical ? length : 26,
    );
  }
  function rebuildTargets(box) {
    drag.targets.replaceChildren();
    drag.options = [];
    perimeter();
    if (!box || !drag.base) return;
    const size = Math.max(10, Math.min(34, Math.floor((box.h - 12) / 3), Math.floor((box.w - 12) / 3)));
    for (const side of sides) {
      const edge = box.edges[side];
      const shared = drag.shared.get(edge);
      if (shared) sharedRail(side, edge, shared);
      if (box.tile === drag.moving) continue;
      const root = replace(drag.base, box.tile, (node) => split(node, drag.moving, side));
      if (drag.reserved.has(arrangement(root))) continue;
      const [dx, dy] = offsetsBySide[side];
      target(
        { kind: 'compass', tile: box.tile, side, root },
        box.x + box.w / 2 + dx * (size + 4),
        box.y + box.h / 2 + dy * (size + 4),
        size,
        size,
      );
    }
  }
  function hitTest(x, y, copy) {
    const { width: w, height: h } = drag.rect;
    const inside = x >= 0 && x <= w && y >= 0 && y <= h;
    const contains = (o) => Math.abs(x - o.x) <= o.w / 2 + 2 && Math.abs(y - o.y) <= o.h / 2 + 2;
    if (drag.copy !== copy) prepareDrag(copy);
    const borders = [x, y, w - x, h - y];
    const distance = Math.min(...borders);
    // Keep the same rail under the pointer through the gap and into the other
    // half of the rail, even when the neighboring tiles have different heights.
    const retained = drag.options.find((o) => o.kind === 'shared' && contains(o));
    if (inside && retained && distance >= 17) return retained;
    const hover = [...layoutBounds.boxes.values()].find(
      (b) => x >= b.x - gap / 2 && x < b.x + b.w + gap / 2 && y >= b.y - gap / 2 && y < b.y + b.h + gap / 2,
    );
    if (hover !== drag.over) {
      drag.over = hover;
      rebuildTargets(hover);
    }
    if (!inside || !drag.base) return;
    // Give a small tile's visible compass point priority over the perimeter's invisible hit area.
    const point = drag.options.find((o) => o.kind === 'compass' && contains(o));
    if (point && !drag.options.some((o) => o.kind === 'outer' && contains(o))) return point;
    if (distance < 17)
      return drag.options.find((o) => o.kind === 'outer' && o.side === sides[borders.indexOf(distance)]);
    return drag.options.find((o) => o.kind !== 'outer' && contains(o));
  }
  function move(ev) {
    if (!drag || drag.id !== ev.pointerId) return;
    if (!drag.started) {
      if (Math.hypot(ev.clientX - drag.x, ev.clientY - drag.y) < 5) return;
      startOverlay();
    }
    const { t, rect, preview, ghost, source } = drag;
    source.classList.toggle('lifting', !ev.altKey);
    const x = ev.clientX - rect.left,
      y = ev.clientY - rect.top;
    const choice = hitTest(x, y, ev.altKey);
    if (drag.lastChoice !== choice || drag.lastCopy !== drag.copy) {
      drag.lastChoice = choice;
      drag.lastCopy = drag.copy;
      for (const o of drag.options) o.el.classList.toggle('chosen', o === choice);
      const label = !choice
        ? 'Drop on a target'
        : choice.kind === 'outer'
          ? 'Workspace · ' + captions[choice.side]
          : choice.kind === 'shared'
            ? alongX(choice.side)
              ? 'Insert column'
              : 'Insert row'
            : 'Split · ' + captions[choice.side];
      ghost.innerHTML = `<b>${ev.altKey ? 'Copy · ' : ''}${views[t.type]}</b><span>${label}</span>`;
      preview.hidden = !choice;
      drag.guide.hidden = choice?.kind !== 'shared';
      drag.result = null;
      if (choice) {
        if (choice.edge) positionBox(drag.guide, ...choice.edge.rect);
        const box = measure(choice.root).boxes.get(drag.moving.key);
        positionBox(preview, box.x, box.y, box.w, box.h);
        drag.result = { root: choice.root, focus: drag.moving.key };
      }
    }
    const over = drag.over;
    const center = over && over.x + over.w / 2;
    const nearCompass = over && Math.abs(y - over.y - over.h / 2) < 82 && Math.abs(x - center) < 95;
    const right = nearCompass ? center + 67 : x + 19;
    const left = (nearCompass ? center - 67 : x - 19) - ghost.offsetWidth;
    ghost.style.left = Math.max(4, right + ghost.offsetWidth > rect.width - 5 ? left : right) + 'px';
    ghost.style.top = clamp(nearCompass ? y - 12 : y + 20, 4, rect.height - 27) + 'px';
  }

  window.addEventListener(
    'keydown',
    (e) => {
      if (e.key === 'Escape' && drag) {
        e.preventDefault();
        e.stopImmediatePropagation();
        finish(false);
        return;
      }
      if (
        e
          .composedPath()[0]
          .closest?.('input,textarea,[contenteditable],dialog,#layouts,[role=slider]') ||
        drag
      )
        return;
      if ((e.metaKey || e.ctrlKey) && !e.shiftKey && e.key.toLowerCase() === 'z') {
        e.preventDefault();
        undo();
      }
    },
    true,
  );
  window.addEventListener('blur', () => finish(false));
  window.addEventListener('resize', () => {
    finish(false);
    arrange();
  });
  css.onload = () => arrange();
  applyLayout(current.initial);
})();
