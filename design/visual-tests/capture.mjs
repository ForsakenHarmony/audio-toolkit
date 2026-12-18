import { mkdir, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { scenes } from './scenes.mjs';
import { launch, openReference, measureReference } from './reference.mjs';

const browser = await launch();
try {
  for (const { width, height, dir } of scenes) {
    await mkdir(dir, { recursive: true });
    const page = await openReference(browser, width, height);
    const reference = await page.evaluate(measureReference);
    reference.chromium = browser.version();
    await page.screenshot({ path: join(dir, 'reference.png') });
    await writeFile(join(dir, 'reference.json'), JSON.stringify(reference, null, 2) + '\n');
    console.log('Captured HTML reference in', dir);
    await page.close();
  }
} finally {
  await browser.close();
}
