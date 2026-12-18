import { chromium } from 'playwright';
import { scale } from './scenes.mjs';

export function launch() {
  return chromium.launch({
    executablePath: process.env.CHROMIUM_PATH,
    args: ['--disable-background-networking', '--force-color-profile=srgb'],
  });
}

export async function openReference(browser, width, height) {
  const page = await browser.newPage({
    viewport: { width, height }, deviceScaleFactor: scale, locale: 'en-US', offline: true,
  });
  const errors = [];
  page.on('pageerror', error => errors.push(error));
  // Stop before the prototype schedules its first simulation tick. Leave the live UI enabled.
  await page.clock.install({ time: new Date('2026-01-01T00:00:00Z') });
  await page.clock.pauseAt(new Date('2026-01-01T00:01:00Z'));
  await page.goto(new URL('../prototypes/workspace.html', import.meta.url).href);
  await page.evaluate(async () => {
    await document.fonts.ready;
    for (const weight of [400, 700]) {
      const faces = await document.fonts.load(`${weight} 12px "Atkinson Hyperlegible"`);
      if (!faces.length) throw Error('Missing Atkinson Hyperlegible ' + weight);
    }
    activate(panels.magnitude);
    cursor = position(1600);
    pinned = true;
    hint('Cursor pinned · Click a plot to release');
    paint();
  });
  await page.clock.runFor(50);
  if (errors.length) throw errors[0];
  return page;
}

// Runs in the prototype’s page context. Use the same coordinate transforms and response
// functions as the canvas so the fixture doesn't drift from the prototype.
export function measureReference() {
  const bounds = node => {
    const { x, y, width, height } = node.getBoundingClientRect();
    return { x, y, width, height };
  };
  const regions = { titlebar: bounds($('header')), workspace: bounds($('main')), footer: bounds($('footer')) };
  for (const panel of all('main .panel')) regions[panel.id] = bounds(panel);

  const styles = ['color', 'backgroundColor', 'backgroundImage', 'borderRadius', 'border',
    'padding', 'gap', 'fontFamily', 'fontSize', 'fontWeight', 'lineHeight', 'fontVariantNumeric'];
  const elements = {};
  for (const selector of ['header', 'footer', '.wordmark', '#layouts button', 'main .split', '.divider',
    '.leaf', '.compare-row > *', '.source-data td', '.item', '.delay-control', '#capture', '#noise']) {
    elements[selector] = all(selector).map(node => describe(node));
  }
  function describe(node, pseudo) {
    const style = getComputedStyle(node, pseudo);
    return { ...(!pseudo && bounds(node)), ...Object.fromEntries(styles.map(key => [key, style[key]])) };
  }

  const axes = {};
  for (const panel of all('main .panel')) {
    const id = panel.id;
    elements['#' + id] = describe(panel);
    elements['#' + id + '::after'] = describe(panel, '::after');
    for (const part of ['.title', '.grip', '.name', '.surface']) {
      const node = panel.querySelector(part);
      if (node) elements['#' + id + ' ' + part] = describe(node);
    }
    const canvas = panel.querySelector('.surface canvas');
    if (!canvas || id === 'impulse' || !canvas.checkVisibility()) continue;
    const rect = bounds(canvas);
    const x = u => rect.x + canvas.clientWidth * toPlot(u);
    // Record the actual marker centers from a redraw, including wrap/zoom effects.
    const ctx = canvas.getContext('2d');
    const dots = [];
    const arc = ctx.arc;
    ctx.arc = function (cx, cy, ...rest) {
      dots.push({ x: rect.x + cx, y: rect.y + cy, color: this.fillStyle });
      return arc.call(this, cx, cy, ...rest);
    };
    try { draw(id); } finally { delete ctx.arc; }
    axes[id] = {
      cursorX: x(cursor), nyquistX: x(position(nyquistHz)), dots,
      ticks: frequencyTicks.map(hz => ({
        hz, x: rect.x + Math.round(canvas.clientWidth * toPlot(position(hz))) + 0.5,
        major: majorFrequencies.has(hz),
      })),
    };
  }
  if (live.t !== 0 || !pinned || shown.size !== 2 || !panels.magnitude.classList.contains('active')) {
    throw Error('Unexpected HTML reference state');
  }
  const traces = [...shown].map(m => {
    const sample = u => [freq(u), magnitude(u, m), phase(u, m), quality(u, m)];
    const width = $('#magnitude canvas').clientWidth;
    const samples = Array.from({ length: Math.floor(width * 2 * dataEnd) + 1 },
      (_, i) => sample(fromPlot(i / (2 * width))));
    return { ...m, cursor: sample(cursor), samples };
  });
  return {
    width: innerWidth, height: innerHeight, scale: devicePixelRatio,
    regions, elements, axes, nyquistHz, historyFolded: $('#frequencyStack').classList.contains('strip'),
    columns: ['frequencyHz', 'magnitudeDb', 'phaseDegrees', 'coherence'], traces,
  };
}
