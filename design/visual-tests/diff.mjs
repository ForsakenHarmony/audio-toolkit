import { PNG } from 'pngjs';

export function crop(image, box, scale) {
  const x = Math.round(box.x * scale);
  const y = Math.round(box.y * scale);
  const width = Math.round((box.x + box.width) * scale) - x;
  const height = Math.round((box.y + box.height) * scale) - y;
  const result = new PNG({ width, height });
  PNG.bitblt(image, result, x, y, width, height, 0, 0);
  return result;
}

// Never align or resize the candidate. A single displaced edge is a real difference.
export function compare(reference, candidate) {
  const { width, height } = reference;
  if (width !== candidate.width || height !== candidate.height) {
    throw Error(`Expected ${width}×${height}, got ${candidate.width}×${candidate.height}`);
  }
  const overlay = new PNG({ width, height });
  const diff = new PNG({ width, height });
  let changed = 0;
  let maxDelta = 0;
  for (let i = 0; i < reference.data.length; i += 4) {
    let delta = 0;
    for (let c = i; c < i + 4; c++) {
      const a = reference.data[c], b = candidate.data[c];
      delta = Math.max(delta, Math.abs(a - b));
      overlay.data[c] = Math.round((a + b) / 2);
    }
    if (delta) changed++;
    maxDelta = Math.max(maxDelta, delta);
    // Warm highlights show small changes, including dark fills. Strong changes approach white.
    diff.data[i] = delta ? 64 + 191 * Math.sqrt(delta / 255) : 0;
    diff.data[i + 1] = delta;
    diff.data[i + 2] = delta;
    diff.data[i + 3] = 255;
  }
  return { overlay, diff, stats: { width, height, changed, maxDelta } };
}

export function edgeErrors(expected, actual, scale) {
  const edges = r => [r.x, r.y, r.x + r.width, r.y + r.height];
  const a = edges(expected), b = edges(actual);
  return Object.fromEntries(['left', 'top', 'right', 'bottom'].map((key, i) =>
    [key, Math.round(b[i] * scale) - Math.round(a[i] * scale)]));
}
