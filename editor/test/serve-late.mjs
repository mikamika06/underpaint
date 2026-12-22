import { spawn } from 'node:child_process';
import { mkdtempSync, mkdirSync, writeFileSync, rmSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { launch, settle, here } from './lib.mjs';

const outDir = process.argv[2] ?? join(here, 'out', 'serve-late');
mkdirSync(outDir, { recursive: true });
const root = resolve(here, '..', '..');
const target = process.env.CARGO_TARGET_DIR ?? join(root, 'target');
const bin = process.env.UNDERPAINT ?? join(target, 'release', 'underpaint');
const dir = mkdtempSync(join(tmpdir(), 'up-late-'));
const server = spawn(bin, ['open', dir, '--serve'], { stdio: ['ignore', 'pipe', 'pipe'] });
let log = '';
server.stdout.on('data', (d) => (log += d));
server.stderr.on('data', (d) => (log += d));
let failed = 0;
const check = (cond, msg) => {
  console.log(`${cond ? 'ok  ' : 'FAIL'} ${msg}`);
  if (!cond) failed++;
};
let browser;
try {
  let url = null;
  for (let i = 0; i < 100 && !url; i++) {
    url = log.match(/http:\/\/127\.0\.0\.1:\d+\/?/)?.[0] ?? null;
    if (!url) await new Promise((r) => setTimeout(r, 100));
  }
  check(!!url, `server started on an empty folder (${url ?? log})`);
  browser = await launch();
  const page = await (await browser.newContext({ viewport: { width: 1280, height: 800 } })).newPage();
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  await page.goto(url);
  await page.waitForFunction(() => window.__upBoot && window.__up?.store.live.value.connected);
  const before = await page.evaluate(() => ({ mode: window.__upBoot.mode, doc: window.__up.store.active.value?.name ?? null, loads: (window.__loads = 1) }));
  check(before.mode === 'served' && before.doc === null, `editor served with no document (${before.mode}, ${before.doc})`);
  writeFileSync(join(dir, 'late.up'), readFileSync(join(root, 'demo', 'login.up'), 'utf8'));
  const t0 = Date.now();
  await page.waitForFunction(() => window.__up.store.tree.value?.frames.length > 0 && window.__up.store.active.value?.name === 'late.up', null, { timeout: 5000 }).catch(() => {});
  const ms = Date.now() - t0;
  await settle(page, 600);
  const after = await page.evaluate(() => {
    const c = document.querySelector('canvas');
    const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data;
    const colours = new Set();
    for (let i = 0; i < d.length; i += 4 * 97) colours.add((d[i] << 16) | (d[i + 1] << 8) | d[i + 2]);
    return { doc: window.__up.store.active.value?.name ?? null, frames: window.__up.store.tree.value?.frames.length ?? 0, colours: colours.size, same: window.__loads === 1 };
  });
  check(after.doc === 'late.up' && after.frames > 0, `file written after load opened by itself in ${ms} ms (${after.doc}, ${after.frames} frame)`);
  check(after.same, 'no reload');
  check(after.colours > 8, `canvas shows content (${after.colours} distinct sampled colours)`);
  await page.screenshot({ path: join(outDir, 'late.png') });
  if (errors.length) console.log('page errors:', errors);
  failed += errors.length;
} finally {
  await browser?.close();
  server.kill('SIGTERM');
  rmSync(dir, { recursive: true, force: true });
}
process.exit(failed ? 1 : 0);
