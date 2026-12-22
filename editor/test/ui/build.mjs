import * as esbuild from 'esbuild';
import { mkdirSync, writeFileSync, existsSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const out = join(here, 'out');
mkdirSync(out, { recursive: true });
const names = process.argv.slice(2).length ? process.argv.slice(2) : ['gallery'];
for (const name of names) {
  const entry = join(here, `${name}.tsx`);
  if (!existsSync(entry)) throw new Error(`no entry ${entry}`);
  writeFileSync(
    join(out, `${name}.html`),
    `<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Underpaint</title><link rel="stylesheet" href="${name}.css"></head><body><div id="app"></div><script type="module" src="${name}.js"></script></body></html>`,
  );
  await esbuild.build({
    entryPoints: [entry],
    bundle: true,
    format: 'esm',
    target: 'es2022',
    outdir: out,
    loader: { '.css': 'css', '.ttf': 'file', '.woff2': 'file', '.up': 'text' },
    assetNames: 'assets/[name]-[hash]',
    jsx: 'automatic',
    jsxImportSource: 'preact',
    logLevel: 'warning',
  });
  console.log('built', join(out, `${name}.html`));
}
