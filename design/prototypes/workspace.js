// Start the workspace after all panes and controls exist.
resetLayout();
setupTitleBar();
setupPlotControls();
setupLegends();
setupHistory();
setupTransfer();
setupImpulse();
setupLive();
setupDevice();
setDelay(live.delay);
transport();
document.fonts.ready.then(paint);

function paint() {
  smoothing = +$('#smooth').value;
  averages = +$('#avg').value;
  wrap = +$('#wrap').value;
  readouts();
  badge('impulse', selected.arrival.toFixed(2) + ' ms');
  const stopped = paused || !generated;
  $('#age').textContent = held ? '−' + age.toFixed(1) + ' s' : stopped ? 'Held' : 'Now';
  $('#follow').textContent = stopped ? 'Latest' : held ? 'Go live' : 'Live';
  $('#sample').textContent = hasData(cursor)
    ? plotData()[Math.min(dataBins - 1, Math.floor(toPlot(cursor) * bins))].toFixed(1) + ' dBFS'
    : 'No data';
  badge('rta', held ? '−' + age.toFixed(1) + ' s' : stopped ? 'Held' : 'Live');
  const level = +$('#output').value;
  $('#db').textContent = level + ' dBFS';
  meters(level);
  for (const id of plots) if (panels[id].parentNode !== spare) draw(id);
  drawOverview();
}
const resize = new ResizeObserver((entries) => {
  for (const { target, contentRect } of entries) {
    target.classList.toggle('narrow', contentRect.width < 350);
    target.classList.toggle('low', contentRect.height < 115);
  }
  paint();
});
for (const p of Object.values(panels)) resize.observe(p);
document.addEventListener('keydown', (e) => {
  if (e.defaultPrevented || e.target.closest('dialog')) return;
  if (e.key === 'Escape') {
    $('.slot.max')?.classList.remove('max');
    updateHeaders();
    pinned = false;
    paint();
  }
  if (e.repeat || e.target.closest('input,select') || e.ctrlKey || e.altKey || e.metaKey) return;
  if (e.code === 'KeyC' && !e.shiftKey) {
    e.preventDefault();
    $('#capture').click();
  }
  if (e.target.closest('button,summary')) return;
  if (e.code === 'Space') {
    e.preventDefault();
    $('#pause').click();
  }
});
setInterval(() => {
  if (document.hidden || !generated) return;
  if (paused) {
    if (rampStart !== null) meters(+$('#output').value);
    return;
  }
  live.t += 0.1;
  advanceHistory();
  paint();
}, 100);
