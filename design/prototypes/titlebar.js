// Q · Project commands and in-memory workspace tabs.
function setupTitleBar() {
  const tabs = $('#layouts'),
    projectMenu = $('#projectMenu'),
    project = $('#projectName');
  function editName(button, label, value, accept, cancel) {
    const field = document.createElement('input');
    field.className = 'name-editor';
    field.setAttribute('aria-label', label);
    field.maxLength = 40;
    field.autocomplete = 'off';
    field.value = value;
    button.replaceWith(field);
    field.onblur = () => {
      const name = field.value.trim();
      field.replaceWith(button);
      if (name) accept(name);
      else cancel?.();
    };
    field.onkeydown = (e) => {
      e.stopPropagation();
      if (e.isComposing || !['Enter', 'Escape'].includes(e.key)) return;
      e.preventDefault();
      if (e.key === 'Escape') field.value = '';
      field.blur();
      (button.isConnected ? button : tabs.querySelector('[aria-selected=true]')).focus();
    };
    field.focus();
    field.select();
  }
  function updateTitle() {
    document.title = project.textContent + ' · ' + current.name + ' · Audio Toolkit';
  }
  function selectLayout(layout) {
    if (layout !== current) {
      current.state = snapshot();
      current = layout;
      applyLayout(current.state ?? current.initial);
      hint('');
    }
    for (const [i, tab] of [...tabs.children].entries()) {
      const active = layouts[i] === current;
      tab.setAttribute('aria-selected', active);
      tab.tabIndex = active ? 0 : -1;
      if (active) {
        $('#workspace').setAttribute('aria-labelledby', tab.id);
        tab.scrollIntoView({ block: 'nearest', inline: 'nearest' });
      }
    }
    updateTitle();
    $('#removeLayout').hidden = !current.custom;
  }
  function renameLayout(tab, item, cancel) {
    editName(
      tab,
      'Layout name',
      item.name,
      (name) => {
        item.name = tab.textContent = name;
        tab.title = name + ' · Double-click to rename';
        updateTitle();
      },
      cancel,
    );
  }
  function renderTabs(layout) {
    tabs.replaceChildren();
    layouts.forEach((item, i) => {
      const tab = document.createElement('button');
      tab.id = 'layout-' + i;
      tab.setAttribute('role', 'tab');
      tab.textContent = item.name;
      tab.title = item.name + ' · Double-click to rename';
      tab.onclick = () => selectLayout(item);
      tab.ondblclick = () => renameLayout(tab, item);
      tabs.append(tab);
    });
    selectLayout(layout);
  }
  tabs.onkeydown = (e) => {
    const i = layouts.indexOf(current);
    const next = { ArrowLeft: i - 1, ArrowRight: i + 1, Home: 0, End: layouts.length - 1 }[e.key];
    if (next === undefined) return;
    e.preventDefault();
    const tab = tabs.children[(next + layouts.length) % layouts.length];
    tab.click();
    tab.focus();
  };
  $('#addLayout').onclick = () => {
    const previous = current;
    const layout = { name: current.name.slice(0, 35) + ' copy', custom: true, initial: snapshot() };
    layouts.push(layout);
    renderTabs(layout);
    renameLayout(tabs.lastElementChild, layout, () => {
      layouts.pop();
      renderTabs(previous);
    });
  };

  let open;
  function dismiss() {
    if (!open) return;
    open.popup.hidden = true;
    open.trigger.setAttribute('aria-expanded', 'false');
    open = null;
  }
  function bindPopup(trigger, popup) {
    trigger.onclick = () => {
      const wasOpen = open?.trigger === trigger;
      dismiss();
      if (wasOpen) return;
      open = { trigger, popup };
      trigger.setAttribute('aria-expanded', 'true');
      popup.hidden = false;
    };
    trigger.onkeydown = (e) => {
      if (e.key !== 'ArrowDown') return;
      e.preventDefault();
      if (popup.hidden) trigger.click();
      popup.querySelector('button,input').focus();
    };
    popup.onkeydown = (e) => {
      if (!['ArrowDown', 'ArrowUp'].includes(e.key)) return;
      e.preventDefault();
      const items = [...popup.querySelectorAll('button:not([hidden]),input')];
      const i = items.indexOf(e.target) + (e.key === 'ArrowDown' ? 1 : -1);
      items[(i + items.length) % items.length].focus();
    };
  }
  function outside(e) {
    if (open && !open.trigger.contains(e.target) && !open.popup.contains(e.target)) dismiss();
  }
  document.addEventListener('pointerdown', outside);
  document.addEventListener('focusin', outside);
  document.addEventListener(
    'keydown',
    (e) => {
      if (open && e.key === 'Escape') {
        e.preventDefault();
        open.trigger.focus();
        dismiss();
      }
    },
    true,
  );
  const menu = $('#commands');
  bindPopup(projectMenu, menu);
  bindPopup($('#settings'), $('#preferences'));
  $('#showCoh').onchange = () => $('#coh').click();
  $('#showHints').onchange = (e) => $('footer').classList.toggle('quiet', !e.target.checked);
  $('#audioSettings').onclick = () => {
    dismiss();
    $('.device').click();
  };
  function command(name, run, key) {
    const item = document.createElement('button');
    item.textContent = name;
    if (key) {
      const shortcut = document.createElement('kbd');
      shortcut.textContent = key;
      item.append(shortcut);
    }
    item.onclick = () => {
      dismiss();
      run();
    };
    menu.append(item);
    return item;
  }
  function renameProject() {
    dismiss();
    editName(projectMenu, 'Project name', project.textContent, (name) => {
      project.textContent = root.previousElementSibling.textContent = name;
      updateTitle();
    });
  }
  projectMenu.ondblclick = renameProject;
  command('Rename project', renameProject);
  command('Capture trace', () => $('#capture').click(), 'C');
  command('Export selected trace…', exportTrace);
  menu.append(document.createElement('hr'));
  command('Solo selected trace', () => $('#solo').click());
  command('Show all traces', () => $('#all').click());
  command('Show live only', () => $('#onlyLive').click());
  command('Return to latest', () => seek(0, false));
  menu.append(document.createElement('hr'));
  command('Maximize / restore pane', () => $('.panel.active .maximize').click());
  command('Reset layout', resetLayout);
  command('Remove layout', () => {
    const i = layouts.indexOf(current);
    layouts.splice(i, 1);
    renderTabs(layouts[i - 1]);
  }).id = 'removeLayout';
  menu.append(document.createElement('hr'));
  command('Workspace controls', () => hint('Drag a grip to swap · Double-click a header to maximize'));
  command('Spectrograph controls', () => hint('Scroll through history · Use − / + to change the time span'));
  renderTabs(current);
}
function exportTrace() {
  const data = ['Frequency (Hz),Magnitude (dB),Phase (deg)'];
  for (let i = 0; i <= 500; i++) {
    const u = i / 500;
    data.push([freq(u), magnitude(u, selected), phase(u, selected)].map((x) => x.toFixed(3)).join(','));
  }
  const a = document.createElement('a');
  a.download = selected.name + '.csv';
  a.href = URL.createObjectURL(new Blob([data.join('\n')], { type: 'text/csv' }));
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
}
