import assert from 'node:assert/strict';
import test from 'node:test';
import { PNG } from 'pngjs';
import { compare, crop, edgeErrors } from './diff.mjs';
import { launch, measureReference, openReference } from './reference.mjs';
import { scale, scenes } from './scenes.mjs';

test('rejects different resolutions and reports signed offsets in device pixels', () => {
  const box = { x: 1.25, y: 1, width: 10, height: 2 };
  assert.deepEqual(edgeErrors(box, { ...box, x: 1.75 }, scale),
    { left: 1, top: 0, right: 1, bottom: 0 });
  assert.throws(() => compare(new PNG({ width: 1, height: 1 }), new PNG({ width: 2, height: 1 })),
    /Expected 1×1/);
});

test('the HTML reference is repeatable and detects one physical pixel of grip movement', async t => {
  const browser = await launch();
  t.after(() => browser.close());
  for (const { width, height } of scenes) {
    const page = await openReference(browser, width, height);
    const scene = await page.evaluate(measureReference);
    const { titlebar, workspace, footer } = scene.regions;
    assert.equal(titlebar.y + titlebar.height, workspace.y);
    assert.equal(workspace.y + workspace.height, footer.y);
    const centerY = box => box.y + box.height / 2;
    assert.equal(centerY(scene.elements['#layouts button'][0]), centerY(titlebar));
    assert.equal(centerY(await page.locator('footer kbd').first().boundingBox()), centerY(footer));
    assert.equal(scene.historyFolded, height === 640);
    assert.equal(scene.axes.magnitude.dots.length, 2);
    assert.equal(scene.axes.phase.cursorX, scene.axes.magnitude.cursorX);
    assert.ok(scene.traces.every(trace => trace.samples.some(sample => sample[3] < 0.8)));
    const before = PNG.sync.read(await page.screenshot());
    await page.close();

    const fresh = await openReference(browser, width, height);
    const after = PNG.sync.read(await fresh.screenshot());
    assert.equal(compare(before, after).stats.changed, 0);
    await fresh.addStyleTag({ content: `#magnitude .grip { transform: translateX(${1 / scale}px) }` });
    const moved = PNG.sync.read(await fresh.screenshot());
    const pane = image => crop(image, scene.regions.magnitude, scale);
    const changes = compare(pane(before), pane(moved)).stats.changed;
    assert.ok(changes > 0, 'grip movement must be visible');
    assert.equal(changes, compare(before, moved).stats.changed);
    await fresh.close();
  }
});

test('Capture live and C select the new measurement with its current input and delay', async t => {
  const browser = await launch();
  t.after(() => browser.close());
  const page = await openReference(browser, 1000, 610);
  const capture = page.locator('#capture');
  assert.match(await capture.innerText(), /Capture live/);
  assert.equal(await capture.getAttribute('aria-keyshortcuts'), 'C');
  const selected = page.locator('summary:text-is("Captured measurements") + div .selected .file');
  const delay = page.locator('.source-data tr', { hasText: 'Ref delay' }).locator('td').first();

  await page.locator('#more').click();
  await page.keyboard.press('c');
  assert.equal(await selected.getAttribute('aria-label'), 'A · Mic 1 · Take 1');
  assert.equal(await delay.textContent(), '2.91 ms');
  await page.locator('#input').selectOption({ index: 2 });
  await page.locator('#align').click();
  await capture.click();
  assert.equal(await selected.getAttribute('aria-label'), 'A · Mic 3 · Take 2');
  assert.equal(await delay.textContent(), '7.65 ms');
  const hint = page.locator('#hint');
  assert.match(await hint.textContent(), /Captured measurements/);
  assert.ok(await hint.evaluate(el => el.scrollWidth <= el.clientWidth), 'capture confirmation fits');
  await page.locator('#projectMenu').click();
  await page.locator('#commands button', { hasText: 'Capture live' }).click();
  assert.equal(await selected.getAttribute('aria-label'), 'A · Mic 3 · Take 3');
});

test('saved takes keep distinct swatches through solo and show all', async t => {
  const browser = await launch();
  t.after(() => browser.close());
  const page = await openReference(browser, 1440, 900);
  const { initial, saved, restored } = await page.evaluate(() => {
    const initial = [...files.keys()].map(trace => trace.color);
    const saved = [];
    for (let i = 0; i < 12; i++) {
      $('#capture').click();
      saved.push(selected.color);
    }
    $('#solo').click();
    $('#all').click();
    const restored = [...files.values()].slice(initial.length)
      .map(row => row.style.getPropertyValue('--color'));
    return { initial, saved, restored };
  });
  assert.deepEqual(restored, saved);
  assert.equal(new Set([...initial, ...saved]).size, initial.length + saved.length);
});

test('docking undoes each plot setting before undoing a duplicate', async t => {
  const browser = await launch();
  t.after(() => browser.close());
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, offline: true });
  await page.goto(new URL('../prototypes/workspace.html?docking', import.meta.url).href);
  const magnitude = page.locator('#workspace .slot[data-view="magnitude"]');
  const range = magnitude.locator('#range');
  const undo = page.locator('[data-undo]');
  await magnitude.locator('.tile-actions').click();
  await page.getByRole('menuitem', { name: 'Duplicate below' }).click();
  assert.equal(await magnitude.count(), 2);
  await range.last().selectOption('24');
  await magnitude.last().locator('#coh').click();
  await page.keyboard.press('Control+z');
  assert.equal(await magnitude.last().locator('#coh').getAttribute('aria-pressed'), 'false');
  assert.equal(await range.last().inputValue(), '24');
  await undo.click();
  assert.equal(await range.last().inputValue(), '18');
  assert.equal(await magnitude.count(), 2);
  await undo.click();
  assert.equal(await magnitude.count(), 1);
  assert.ok(await undo.isDisabled());
});
