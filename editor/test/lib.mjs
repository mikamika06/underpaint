import http from 'node:http';
import { readFile, stat } from 'node:fs/promises';
import { join, extname, dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright-core';

export const here = dirname(fileURLToPath(import.meta.url));
export const dist = resolve(here, '..', 'dist');

const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.json': 'application/json', '.png': 'image/png', '.wasm': 'application/wasm', '.ttf': 'font/ttf', '.woff2': 'font/woff2', '.up': 'text/plain', '.svg': 'image/svg+xml' };

export function serve(root = dist, port = 0, api = null) {
  return new Promise((ok) => {
    const srv = http.createServer(async (req, res) => {
      const url = new URL(req.url, 'http://x');
      if (api && url.pathname.startsWith('/api/')) return api(req, res, url);
      let p = join(root, decodeURIComponent(url.pathname));
      try {
        if ((await stat(p)).isDirectory()) p = join(p, 'index.html');
        const body = await readFile(p);
        res.writeHead(200, { 'content-type': TYPES[extname(p)] ?? 'application/octet-stream', 'cache-control': 'no-store' });
        res.end(body);
      } catch {
        res.writeHead(404);
        res.end('not found');
      }
    });
    srv.listen(port, '127.0.0.1', () => ok({ srv, url: `http://127.0.0.1:${srv.address().port}/` }));
  });
}

export async function launch() {
  const args = ['--disable-gpu-vsync', '--disable-frame-rate-limit'];
  return chromium.launch({ headless: true, args: process.env.UP_VSYNC ? [] : args });
}

export async function openEditor(browser, url, { w = 1440, h = 900, dpr = 2, blank = false } = {}) {
  const ctx = await browser.newContext({ viewport: { width: w, height: h }, deviceScaleFactor: dpr });
  const page = await ctx.newPage();
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  page.on('console', (m) => {
    if (m.type() === 'error') errors.push(m.text());
  });
  await page.goto(url);
  if (blank) await page.waitForFunction(() => window.__upBoot && window.__up && window.__upOpenText);
  else await page.waitForFunction(() => window.__upBoot && window.__up && window.__up.store.tree.value);
  await page.waitForTimeout(400);
  return { ctx, page, errors };
}

export async function settle(page, ms = 400) {
  await page.waitForTimeout(ms);
  await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
}

export function assert(cond, msg) {
  if (!cond) throw new Error('assertion failed: ' + msg);
}
