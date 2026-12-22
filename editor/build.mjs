import * as esbuild from 'esbuild';
import { cpSync, mkdirSync, readdirSync, readFileSync, writeFileSync, existsSync, statSync } from 'node:fs';
import { join, resolve, dirname, basename } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, '..');
const watch = process.argv.includes('--watch');
const serve = process.argv.includes('--serve');
const dist = join(here, 'dist');
mkdirSync(dist, { recursive: true });
cpSync(join(here, 'public'), dist, { recursive: true });

function copyDemos() {
  const out = join(dist, 'demo');
  mkdirSync(out, { recursive: true });
  const list = [];
  const sources = [join(repo, 'demo'), join(repo, 'gallery', 'docs')];
  for (const dir of sources) {
    if (!existsSync(dir)) continue;
    for (const f of readdirSync(dir).sort()) {
      if (statSync(join(dir, f)).isDirectory()) {
        cpSync(join(dir, f), join(out, f), { recursive: true });
        continue;
      }
      if (!f.endsWith('.up')) continue;
      const text = readFileSync(join(dir, f), 'utf8');
      cpSync(join(dir, f), join(out, f));
      const about = text.match(/^\/\/\s*about:\s*(.+)$/m);
      list.push({ name: basename(f, '.up'), title: about ? about[1].trim() : basename(f, '.up'), path: `demo/${f}` });
    }
  }
  writeFileSync(join(out, 'index.json'), JSON.stringify(list, null, 2));
}

function copyFonts() {
  const src = join(repo, 'assets', 'fonts');
  if (!existsSync(src)) return;
  const out = join(dist, 'fonts');
  mkdirSync(out, { recursive: true });
  for (const f of readdirSync(src)) if (/\.(ttf|otf|woff2|txt)$/i.test(f)) cpSync(join(src, f), join(out, f));
}

function copyWasm() {
  if (existsSync(join(here, 'public', 'underpaint.wasm'))) return;
  const target = process.env.CARGO_TARGET_DIR || join(repo, '..', 'underpaint-wt', 'target');
  const cands = [process.env.UP_WASM, join(target, 'wasm32-unknown-unknown', 'release', 'underpaint_wasm.wasm'), join(repo, 'target', 'wasm32-unknown-unknown', 'release', 'underpaint_wasm.wasm')].filter(Boolean);
  const found = cands.filter((p) => existsSync(p)).sort((a, b) => statSync(b).mtimeMs - statSync(a).mtimeMs)[0];
  if (found) cpSync(found, join(dist, 'underpaint.wasm'));
  else if (!existsSync(join(dist, 'underpaint.wasm'))) console.warn('underpaint.wasm not found; build it with cargo build --release --target wasm32-unknown-unknown -p underpaint-wasm');
}

copyDemos();
copyFonts();
copyWasm();

const opts = {
  entryPoints: [join(here, 'src', 'main.tsx')],
  bundle: true,
  minify: !watch,
  sourcemap: watch,
  format: 'esm',
  target: 'es2022',
  outdir: dist,
  loader: { '.css': 'css', '.ttf': 'file', '.woff2': 'file' },
  assetNames: 'assets/[name]-[hash]',
  jsx: 'automatic',
  jsxImportSource: 'preact',
};

if (watch) {
  const ctx = await esbuild.context(opts);
  await ctx.watch();
  if (serve) {
    const { port } = await ctx.serve({ servedir: dist, port: 5174 });
    console.log(`http://127.0.0.1:${port}`);
  }
} else {
  await esbuild.build(opts);
}
