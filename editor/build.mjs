import * as esbuild from 'esbuild';
import { cpSync, mkdirSync } from 'node:fs';

const watch = process.argv.includes('--watch');
const serve = process.argv.includes('--serve');
mkdirSync('dist', { recursive: true });
cpSync('public', 'dist', { recursive: true });

const opts = {
  entryPoints: ['src/main.tsx'],
  bundle: true,
  minify: !watch,
  sourcemap: watch,
  format: 'esm',
  target: 'es2022',
  outdir: 'dist',
  loader: { '.css': 'css', '.ttf': 'file', '.woff2': 'file' },
  assetNames: 'assets/[name]-[hash]',
  jsx: 'automatic',
  jsxImportSource: 'preact',
};

if (watch) {
  const ctx = await esbuild.context(opts);
  await ctx.watch();
  if (serve) {
    const { port } = await ctx.serve({ servedir: 'dist', port: 5174 });
    console.log(`http://127.0.0.1:${port}`);
  }
} else {
  await esbuild.build(opts);
}
