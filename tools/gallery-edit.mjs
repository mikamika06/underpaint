import { spawn, execFileSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, '..');
const require = createRequire(join(repo, 'editor', 'package.json'));
const { chromium } = require('playwright-core');

const spec = JSON.parse(readFileSync(process.argv[2], 'utf8'));
const bin = spec.bin ?? fileURLToPath(new URL('../target/release/underpaint', import.meta.url));
const work = resolve(spec.work);
mkdirSync(work, { recursive: true });
const docName = basename(spec.doc);
const docPath = join(work, docName);
copyFileSync(spec.doc, docPath);

const fmt = (text) => {
  const t = join(work, '.fmt.up');
  writeFileSync(t, text);
  return execFileSync(bin, ['fmt', t], { encoding: 'utf8' });
};
const render = (screen, out) => execFileSync(bin, ['render', docPath, '--screen', screen, '--scale', '2', '-o', out], { stdio: ['ignore', 'pipe', 'pipe'] });

const server = spawn(bin, ['open', work, '--serve', '--port', '0'], { stdio: ['ignore', 'pipe', 'pipe'] });
const url = await new Promise((ok, fail) => {
  let buf = '';
  server.stdout.on('data', (d) => {
    buf += d;
    const m = buf.match(/http:\/\/127\.0\.0\.1:\d+\/?/);
    if (m) ok(m[0].replace(/\/?$/, '/'));
  });
  server.on('exit', (c) => fail(new Error(`server exited ${c}`)));
  setTimeout(() => fail(new Error('server did not start')), 15000);
});

const browser = await chromium.launch({ headless: true, args: ['--disable-gpu-vsync'] });
const results = [];
try {
  const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 });
  const page = await ctx.newPage();
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  await page.goto(`${url}?file=${encodeURIComponent(docName)}`);
  await page.waitForFunction(() => window.__upBoot && window.__up && window.__up.store.tree.value);
  await page.waitForTimeout(600);

  const settle = async (ms = 250) => {
    await page.waitForTimeout(ms);
    await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
  };
  const sel = () => page.evaluate(() => window.__up.store.selectedNodes.value.map((n) => n.path));
  const box = (path) =>
    page.evaluate((path) => {
      const { store, view } = window.__up;
      const n = store.tree.value.nodes.find((x) => x.path === path && !x.sub);
      if (!n) return null;
      const r = view.host.getBoundingClientRect();
      const a = store.toScreen({ x: n.m[4], y: n.m[5] });
      const z = store.viewport.value.zoom;
      return { x: r.left + a.x, y: r.top + a.y, w: n.w * z, h: n.h * z };
    }, path);
  const focusScreen = async (screen) => {
    await page.evaluate((screen) => {
      const { store } = window.__up;
      const f = store.tree.value.nodes.find((x) => x.path === screen && !x.sub);
      const r = { x: f.m[4], y: f.m[5], w: f.w, h: f.h };
      store.select([]);
      store.zoomTo(r, { padding: 48, animate: false, maxZoom: 1 });
    }, screen);
    await settle(400);
  };
  const center = (b, fx = 0.5, fy = 0.5) => [b.x + b.w * fx, b.y + b.h * fy];
  const selectByClicks = async (path) => {
    const b = await box(path);
    if (!b) throw new Error(`no node ${path}`);
    const [x, y] = center(b);
    await page.mouse.click(x, y);
    await settle(120);
    for (let i = 0; i < 6 && (await sel())[0] !== path; i++) {
      await page.mouse.dblclick(x, y);
      await settle(120);
    }
    const s = await sel();
    if (s[0] !== path) throw new Error(`could not select ${path}: ${JSON.stringify(s)}`);
    return [x, y];
  };
  const waitSaved = async (before) => {
    for (let i = 0; i < 60; i++) {
      await page.waitForTimeout(100);
      const now = readFileSync(docPath, 'utf8');
      if (now !== before) return now;
    }
    throw new Error('the edit was not saved to disk');
  };

  for (const e of spec.edits) {
    const dir = resolve(e.out);
    mkdirSync(dir, { recursive: true });
    render(e.screen, join(dir, 'before.png'));
    await focusScreen(e.focus ?? e.screen);
    const before = readFileSync(docPath, 'utf8');
    const t0 = Date.now();
    if (e.type === 'text') {
      const [x, y] = await selectByClicks(e.path);
      await page.mouse.dblclick(x, y);
      await settle(150);
      const open = await page.evaluate(() => !!document.querySelector('.up-text-editor'));
      if (!open) throw new Error(`text editor did not open on ${e.path}`);
      await page.keyboard.press('Meta+a');
      await page.keyboard.type(e.value, { delay: 30 });
      await page.keyboard.press('Escape');
    } else if (e.type === 'color') {
      await selectByClicks(e.path);
      await settle(200);
      const sw = page.locator('section.up-section', { has: page.locator('.up-section-title', { hasText: /^Fill$/ }) }).locator('.up-paintrow-swatch').first();
      await sw.click();
      await settle(200);
      if (e.value.startsWith('$')) {
        await page.locator('.up-paint-tabs [role=tab]', { hasText: 'Tokens' }).click();
        await settle(150);
        await page.locator('.up-paint-token', { has: page.locator('.up-paint-token-name', { hasText: new RegExp(`^${e.value.slice(1)}$`) }) }).first().click();
      } else {
        await page.locator('.up-paint-tabs [role=tab]').first().click();
        await settle(150);
        const hex = page.locator('input[aria-label="Hex colour"]').first();
        await hex.click();
        await page.keyboard.press('Meta+a');
        await page.keyboard.type(e.value.replace(/^#/, ''), { delay: 30 });
        await page.keyboard.press('Enter');
      }
      await settle(150);
      await page.keyboard.press('Escape');
    } else if (e.type === 'reorder') {
      const [x, y] = await selectByClicks(e.path);
      const t = await box(e.after);
      if (!t) throw new Error(`no node ${e.after}`);
      const horizontal = e.axis === 'x';
      const to = horizontal ? [t.x + t.w * 0.85, t.y + t.h * 0.5] : [t.x + t.w * 0.5, t.y + t.h * 0.85];
      await page.mouse.move(x, y);
      await page.mouse.down();
      for (let i = 1; i <= 16; i++) await page.mouse.move(x + ((to[0] - x) * i) / 16 + (horizontal ? 0 : 2), y + ((to[1] - y) * i) / 16);
      await settle(120);
      await page.mouse.up();
    } else throw new Error(`unknown edit ${e.type}`);
    const after = await waitSaved(before);
    await settle(300);
    await page.screenshot({ path: join(dir, 'editor.png') });
    render(e.screen, join(dir, 'after.png'));
    writeFileSync(join(work, '.a.up'), fmt(before));
    writeFileSync(join(work, '.b.up'), fmt(after));
    let d = '';
    try {
      execFileSync('diff', [join(work, '.a.up'), join(work, '.b.up')], { encoding: 'utf8' });
    } catch (x) {
      d = x.stdout;
    }
    const removed = d.split('\n').filter((l) => l.startsWith('< ')).map((l) => l.slice(2));
    const added = d.split('\n').filter((l) => l.startsWith('> ')).map((l) => l.slice(2));
    const r = { screen: e.screen, type: e.type, path: e.path, value: e.value, after: e.after, ms: Date.now() - t0, removed, added };
    writeFileSync(join(dir, 'edit.json'), JSON.stringify(r, null, 2));
    results.push(r);
    console.log(`${e.screen} ${e.type} ${e.path}: -${removed.length} +${added.length} lines`);
  }
  if (errors.length) console.log('page errors:', errors.slice(0, 3));
  copyFileSync(docPath, resolve(spec.result));
} finally {
  await browser.close();
  server.kill('SIGTERM');
}
console.log(JSON.stringify(results.map((r) => ({ screen: r.screen, type: r.type, removed: r.removed, added: r.added })), null, 1));
