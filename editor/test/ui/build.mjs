import * as esbuild from 'esbuild';
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const out = join(here, 'out');
mkdirSync(out, { recursive: true });
writeFileSync(
  join(out, 'gallery.html'),
  `<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Underpaint UI</title><link rel="stylesheet" href="gallery.css"></head><body><div id="app"></div><script type="module" src="gallery.js"></script></body></html>`,
);
await esbuild.build({
  entryPoints: [join(here, 'gallery.tsx')],
  bundle: true,
  format: 'esm',
  target: 'es2022',
  outdir: out,
  loader: { '.css': 'css', '.ttf': 'file', '.woff2': 'file' },
  assetNames: 'assets/[name]-[hash]',
  jsx: 'automatic',
  jsxImportSource: 'preact',
  logLevel: 'warning',
});
console.log('built', out);
