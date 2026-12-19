import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { parseArgs } from 'node:util';
import { PNG } from 'pngjs';
import { compare, crop, edgeErrors } from './diff.mjs';
import { root, scale, scenes } from './scenes.mjs';

const { values } = parseArgs({ options: {
  check: { type: 'boolean' },
  'check-geometry': { type: 'boolean' },
  region: { type: 'string' },
  baseline: { type: 'string' },
} });
if (values.baseline && values['check-geometry']) {
  throw Error('Geometry checks require the HTML reference. Omit --baseline.');
}
const load = path => PNG.sync.read(readFileSync(path));
const json = path => JSON.parse(readFileSync(path, 'utf8'));

for (const { width, height, dir } of scenes) {
  const size = basename(dir);
  const { regions } = json(join(dir, 'reference.json'));
  if (values.region && !Object.hasOwn(regions, values.region)) {
    throw Error('Expected region ' + Object.keys(regions).join(', '));
  }
  const ref = values.baseline ? join(values.baseline, size, 'native.png') : join(dir, 'reference.png');
  const reference = load(ref);
  if (reference.width !== width * scale || reference.height !== height * scale) {
    throw Error('Unexpected image dimensions in ' + ref);
  }
  const path = join(dir, 'native.png');
  execFileSync('cargo', ['run', '--locked', '--quiet', '-p', 'audio-toolkit-demo', '--example',
    'capture_workspace', '--', String(width), String(height), path], { cwd: root, stdio: 'inherit' });
  const native = load(path);
  const geometry = json(join(dir, 'native.json'));
  const report = { reference: ref, regions: {} };
  const full = compare(reference, native);
  function save(name, { diff, overlay, stats }) {
    const prefix = name === 'full' ? '' : name + '-';
    writeFileSync(join(dir, prefix + 'diff.png'), PNG.sync.write(diff));
    writeFileSync(join(dir, prefix + 'overlay.png'), PNG.sync.write(overlay));
    report.regions[name] = stats;
  }
  save('full', full);
  for (const [name, box] of Object.entries(regions)) {
    if (values.region && values.region !== name) continue;
    save(name, compare(crop(reference, box, scale), crop(native, box, scale)));
    if (geometry[name] && !values.baseline) {
      report.regions[name].edgeErrorsPx = edgeErrors(box, geometry[name], scale);
    }
    if (values['check-geometry']) {
      const errors = report.regions[name].edgeErrorsPx;
      if (!errors || Object.values(errors).some(px => !Number.isFinite(px) || Math.abs(px) > 1)) {
        console.error(size, name, 'expected all edges within 1 physical pixel of the HTML reference', errors ?? 'missing bounds');
        process.exitCode = 1;
      }
    }
  }
  writeFileSync(join(dir, 'report.json'), JSON.stringify(report, null, 2) + '\n');
  const { changed, width: w, height: h } = report.regions[values.region ?? 'full'];
  console.log(`${size} ${values.region ?? 'full'} — ${changed} of ${w * h} pixels differ (${dir})`);
  if ((values.check || values.baseline) && changed) process.exitCode = 1;
}
