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
