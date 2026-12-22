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
  cpSync(join(src, 'licenses'), join(out, 'licenses'), { recursive: true });
}

function copyLibrary() {
  const src = join(repo, 'assets', 'library');
  if (!existsSync(src)) return;
  const out = join(dist, 'library');
  mkdirSync(out, { recursive: true });
  for (const f of readdirSync(src)) if (/\.(jpe?g|png|webp|json|txt)$/i.test(f)) cpSync(join(src, f), join(out, f));
}

function copyIcons() {
  const out = join(dist, 'icons');
  mkdirSync(out, { recursive: true });
  for (const f of ['phosphor.z', 'LICENSE-phosphor.txt', 'LICENSE-lucide.txt']) cpSync(join(repo, 'assets', 'icons', f), join(out, f));
}

function copyLicenses() {
  const out = join(dist, 'licenses');
  mkdirSync(out, { recursive: true });
  for (const name of ['preact', '@preact/signals', '@preact/signals-core']) cpSync(join(here, 'node_modules', name, 'LICENSE'), join(out, `${name.replace(/^@/, '').replace('/', '-')}.txt`));
}

async function copyWasm() {
  const shared = join(repo, '..', 'underpaint-wt', 'target');
  const target = process.env.CARGO_TARGET_DIR || (existsSync(shared) ? shared : join(repo, 'target'));
  const src = process.env.UP_WASM || join(target, 'wasm32-unknown-unknown', 'release', 'underpaint_wasm.wasm');
  const how = 'cargo build --release --target wasm32-unknown-unknown -p underpaint-wasm';
  if (!existsSync(src)) {
    console.error(`underpaint.wasm is missing at ${src}\nbuild it with: ${how}\nor point UP_WASM at a wasm built that way`);
    process.exit(1);
  }
  const bytes = readFileSync(src);
  const { instance } = await WebAssembly.instantiate(bytes, {});
  const x = instance.exports;
  x.up_version();
  const info = JSON.parse(new TextDecoder().decode(new Uint8Array(x.memory.buffer, x.up_out_ptr(), x.up_out_len())));
  if (info.embed_fonts !== false || info.embed_library !== false || info.embed_icons !== false) {
    console.error(`${src} was built with fonts, library photos or the Phosphor icons embedded (${(bytes.length / 1e6).toFixed(1)} MB); the editor loads them lazily and needs the lean build\nrebuild it alone with: ${how}`);
    process.exit(1);
  }
  writeFileSync(join(dist, 'underpaint.wasm'), bytes);
  console.log(`underpaint.wasm ${(bytes.length / 1e6).toFixed(2)} MB from ${src}`);
}

copyDemos();
copyFonts();
copyLibrary();
copyIcons();
copyLicenses();
await copyWasm();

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
