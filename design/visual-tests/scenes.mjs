import { fileURLToPath } from 'node:url';
import { join } from 'node:path';

export const root = fileURLToPath(new URL('../..', import.meta.url));
export const output = join(root, 'target/visual-tests');
export const scale = 2;
export const scenes = [[1440, 900], [1100, 700], [1100, 640]].map(([width, height]) => ({
  width, height, dir: join(output, `${width}x${height}`),
}));
