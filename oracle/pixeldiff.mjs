import { chromium } from 'playwright-core';
import { PNG } from 'pngjs';
import { execFileSync } from 'node:child_process';
import { createServer } from 'node:http';
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, symlinkSync, writeFileSync, copyFileSync } from 'node:fs';
import { basename, dirname, extname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');
const bin = process.env.UNDERPAINT || join(root, 'target', 'release', 'underpaint');
const args = process.argv.slice(2);
const opt = (name, dflt) => {
  const i = args.indexOf(name);
  return i >= 0 ? args[i + 1] : dflt;
};
const valued = new Set(['--scales', '--targets', '--out', '--only']);
const inputs = args.filter((a, i) => !a.startsWith('--') && !valued.has(args[i - 1]));
const scales = opt('--scales', '1,2').split(',').map(Number);
const targets = opt('--targets', 'html,react').split(',');
const outDir = resolve(opt('--out', join(here, 'pixeldiff-out')));
const only = opt('--only', null);
const deps = resolve(process.env.REACT_DEPS || join(here, '.react-deps'));
const THRESH = 0.1 * 255;

const files = [];
for (const p of inputs.length ? inputs : [join(root, 'tests', 'export-cases')]) {
  if (statSync(p).isDirectory()) {
    for (const f of readdirSync(p).sort()) if (f.endsWith('.up')) files.push(join(p, f));
  } else files.push(p);
}

rmSync(outDir, { recursive: true, force: true });
mkdirSync(outDir, { recursive: true });
const work = join(outDir, 'work');
mkdirSync(work, { recursive: true });

const run = (cmd, argv, cwd) => execFileSync(cmd, argv, { cwd, stdio: ['ignore', 'pipe', 'pipe'] }).toString();

const mime = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.ttf': 'font/ttf', '.woff2': 'font/woff2', '.png': 'image/png', '.jpg': 'image/jpeg', '.jpeg': 'image/jpeg', '.webp': 'image/webp', '.svg': 'image/svg+xml', '.json': 'application/json' };
let serveRoot = work;
const PREFIX = '/nested/site/';
const server = createServer((req, res) => {
  const raw = decodeURIComponent(new URL(req.url, 'http://x').pathname);
  const url = raw.startsWith(PREFIX) ? raw.slice(PREFIX.length - 1) : null;
  let p = url === null ? '' : join(serveRoot, url);
  if (existsSync(p) && statSync(p).isDirectory()) p = join(p, 'index.html');
  if (url === null || !p.startsWith(serveRoot) || !existsSync(p)) {
    res.writeHead(404);
    res.end();
    return;
  }
  res.writeHead(200, { 'content-type': mime[extname(p)] || 'application/octet-stream', 'cache-control': 'no-store' });
  res.end(readFileSync(p));
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const port = server.address().port;

function ensureDeps(pkgPath) {
  const pkg = JSON.parse(readFileSync(pkgPath, 'utf8'));
  const stamp = join(deps, 'node_modules', '.underpaint-stamp.json');
  const have = existsSync(stamp) && existsSync(join(deps, 'node_modules')) ? JSON.parse(readFileSync(stamp, 'utf8')) : { dependencies: {}, devDependencies: {} };
  const need = (k) => Object.entries(pkg[k] || {}).some(([n, v]) => have[k][n] !== v);
  if (!need('dependencies') && !need('devDependencies')) return;
  const want = { dependencies: { ...have.dependencies, ...pkg.dependencies }, devDependencies: { ...have.devDependencies, ...pkg.devDependencies } };
  mkdirSync(deps, { recursive: true });
  writeFileSync(join(deps, 'package.json'), JSON.stringify({ name: 'react-deps', private: true, type: 'module', ...want }, null, 2));
  const t = Date.now();
  run('npm', ['install', '--no-audit', '--no-fund', '--loglevel=error'], deps);
  writeFileSync(stamp, JSON.stringify(want));
  console.log(`react deps installed in ${((Date.now() - t) / 1000).toFixed(1)} s`);
}

function decode(path) {
  return PNG.sync.read(readFileSync(path));
}

function over(png) {
  const d = png.data;
  const out = new Float32Array(png.width * png.height * 3);
  for (let i = 0, j = 0; i < d.length; i += 4, j += 3) {
    const a = d[i + 3] / 255;
    out[j] = d[i] * a + 255 * (1 - a);
    out[j + 1] = d[i + 1] * a + 255 * (1 - a);
    out[j + 2] = d[i + 2] * a + 255 * (1 - a);
  }
  return out;
}

function compare(aPath, bPath, heatPath, sbsPath) {
  const a = decode(aPath);
  const b = decode(bPath);
  const w = Math.max(a.width, b.width);
  const h = Math.max(a.height, b.height);
  const A = over(a);
  const B = over(b);
  let differ = 0;
  let sum = 0;
  let max = 0;
  const heat = new PNG({ width: w, height: h });
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const o = (y * w + x) * 4;
      const inA = x < a.width && y < a.height;
      const inB = x < b.width && y < b.height;
      let dm = 255;
      let dsum = 255 * 3;
      let gray = 255;
      if (inA && inB) {
        const ia = (y * a.width + x) * 3;
        const ib = (y * b.width + x) * 3;
        const dr = Math.abs(A[ia] - B[ib]);
        const dg = Math.abs(A[ia + 1] - B[ib + 1]);
        const db = Math.abs(A[ia + 2] - B[ib + 2]);
        dm = Math.max(dr, dg, db);
        dsum = dr + dg + db;
        gray = 0.299 * A[ia] + 0.587 * A[ia + 1] + 0.114 * A[ia + 2];
      }
      if (dm > THRESH) differ++;
      sum += dsum / 3;
      if (dm > max) max = dm;
      const base = 255 - (255 - gray) * 0.22;
      const t = Math.min(1, dm / 96);
      heat.data[o] = Math.round(base * (1 - t) + 230 * t);
      heat.data[o + 1] = Math.round(base * (1 - t) + 20 * t);
      heat.data[o + 2] = Math.round(base * (1 - t) + 60 * t);
      heat.data[o + 3] = 255;
    }
  }
  writeFileSync(heatPath, PNG.sync.write(heat));
  if (sbsPath) {
    const gap = 12;
    const sbs = new PNG({ width: w * 3 + gap * 2, height: h });
    sbs.data.fill(255);
    const blit = (src, dx) => {
      for (let y = 0; y < src.height; y++) {
        for (let x = 0; x < src.width; x++) {
          const s = (y * src.width + x) * 4;
          const o = (y * sbs.width + x + dx) * 4;
          const al = src.data[s + 3] / 255;
          for (let k = 0; k < 3; k++) sbs.data[o + k] = Math.round(src.data[s + k] * al + 255 * (1 - al));
          sbs.data[o + 3] = 255;
        }
      }
    };
    blit(a, 0);
    blit(b, w + gap);
    blit(heat, (w + gap) * 2);
    writeFileSync(sbsPath, PNG.sync.write(sbs));
  }
  const n = w * h;
  return { differ: (100 * differ) / n, mean: (100 * sum) / n / 255, max: Math.round(max), size: `${a.width}x${a.height}` + (a.width !== b.width || a.height !== b.height ? ` vs ${b.width}x${b.height}` : '') };
}

const browser = await chromium.launch({
  headless: true,
  args: ['--font-render-hinting=none', '--force-color-profile=srgb', '--disable-lcd-text'],
});

async function shoot(url, w, h, scale, path) {
  const ctx = await browser.newContext({ viewport: { width: Math.ceil(w), height: Math.ceil(h) }, deviceScaleFactor: scale });
  const page = await ctx.newPage();
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  page.on('console', (m) => {
    if (m.type() === 'error') errors.push(m.text());
  });
  await page.goto(url, { waitUntil: 'load' });
  await page.evaluate(async () => {
    await document.fonts.ready;
    await Promise.all([...document.images].map((im) => (im.complete ? null : new Promise((r) => { im.onload = im.onerror = r; }))));
  });
  await page.waitForTimeout(50);
  await page.screenshot({ path, clip: { x: 0, y: 0, width: Math.ceil(w), height: Math.ceil(h) } });
  await ctx.close();
  return errors;
}

const rows = [];
try {
  for (const file of files) {
    const caseName = basename(file, '.up');
    if (only && !caseName.includes(only)) continue;
    const lay = JSON.parse(run(bin, ['layout', file]));
    const list = Array.isArray(lay) ? lay : [lay];
    for (const L of list) {
      const id = list.length > 1 ? `${caseName}-${L.screen}` : caseName;
      const dir = join(work, id);
      mkdirSync(dir, { recursive: true });
      const urls = {};
      if (targets.includes('html')) {
        run(bin, ['export', file, '--screen', L.screen, '--to', 'html', '-o', join(dir, 'html')]);
        const h = join(dir, 'html');
        urls.html = existsSync(join(h, 'index.html')) ? h : join(h, readdirSync(h).find((d) => existsSync(join(h, d, 'index.html'))) ?? '');
      }
      if (targets.includes('react')) {
        const proj = join(dir, 'react');
        run(bin, ['export', file, '--screen', L.screen, '--to', 'react', '-o', proj]);
        ensureDeps(join(proj, 'package.json'));
        symlinkSync(join(deps, 'node_modules'), join(proj, 'node_modules'), 'dir');
        const t = Date.now();
        try {
          run(join(proj, 'node_modules', '.bin', 'tsc'), ['-p', proj], proj);
          run(join(proj, 'node_modules', '.bin', 'vite'), ['build', '--logLevel', 'error'], proj);
          urls.react = join(proj, 'dist');
        } catch (e) {
          console.log(`${id}: react build failed\n${e.stdout || ''}${e.stderr || ''}`);
          rows.push({ case: id, screen: L.screen, target: 'react', scale: 0, error: 'build failed' });
        }
        rows.buildMs = (rows.buildMs || 0) + (Date.now() - t);
      }
      for (const scale of scales) {
        const core = join(outDir, `${id}@${scale}x-core.png`);
        run(bin, ['render', file, '--screen', L.screen, '--scale', String(scale), '-o', core]);
        for (const [target, siteRoot] of Object.entries(urls)) {
          const shot = join(outDir, `${id}@${scale}x-${target}.png`);
          serveRoot = siteRoot;
          const errors = await shoot(`http://127.0.0.1:${port}${PREFIX}`, L.w, L.h, scale, shot);
          const r = compare(core, shot, join(outDir, `${id}@${scale}x-${target}-diff.png`), join(outDir, `${id}@${scale}x-${target}-sbs.png`));
          rows.push({ case: id, screen: L.screen, target, scale, ...r, errors: errors.length ? errors.slice(0, 3) : undefined });
          console.log(`${id.padEnd(28)} ${target.padEnd(6)} @${scale}x  >10%: ${r.differ.toFixed(2).padStart(6)} %  mean: ${r.mean.toFixed(3).padStart(6)} %  max ${String(r.max).padStart(3)}  ${r.size}${errors.length ? '  ERRORS ' + errors[0] : ''}`);
        }
        if (urls.html && urls.react) {
          const a = join(outDir, `${id}@${scale}x-html.png`);
          const b = join(outDir, `${id}@${scale}x-react.png`);
          const r = compare(a, b, join(outDir, `${id}@${scale}x-react-vs-html-diff.png`), null);
          rows.push({ case: id, screen: L.screen, target: 'react-vs-html', scale, ...r });
          if (r.differ > 0) console.log(`${id.padEnd(28)} react vs html @${scale}x  >10%: ${r.differ.toFixed(3)} %  max ${r.max}`);
        }
      }
    }
  }
} finally {
  await browser.close();
  server.close();
}

const ok = rows.filter((r) => !r.error);
const agg = {};
for (const r of ok) {
  const k = `${r.target}@${r.scale}x`;
  agg[k] = agg[k] || { n: 0, differ: 0, mean: 0, worst: null };
  agg[k].n++;
  agg[k].differ += r.differ;
  agg[k].mean += r.mean;
  if (!agg[k].worst || r.differ > agg[k].worst.differ) agg[k].worst = { case: r.case, differ: +r.differ.toFixed(3) };
}
for (const k of Object.keys(agg)) {
  agg[k].differ = +(agg[k].differ / agg[k].n).toFixed(3);
  agg[k].mean = +(agg[k].mean / agg[k].n).toFixed(4);
}
const summary = { threshold: '10% per channel', screens: new Set(rows.map((r) => r.case)).size, failed_builds: rows.filter((r) => r.error).length, by_target: agg };
console.log(JSON.stringify(summary, null, 1));
let md = '| case | target | scale | pixels >10 % | mean abs diff | max |\n|---|---|---|---|---|---|\n';
for (const r of ok) md += `| ${r.case} | ${r.target} | ${r.scale}x | ${r.differ.toFixed(2)} % | ${r.mean.toFixed(3)} % | ${r.max} |\n`;
writeFileSync(join(outDir, 'pixeldiff.md'), md);
writeFileSync(join(outDir, 'pixeldiff.json'), JSON.stringify({ summary, rows: ok.concat(rows.filter((r) => r.error)) }, null, 1));
