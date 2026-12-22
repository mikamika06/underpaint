import { createRequire } from 'node:module';
import http from 'node:http';
import { readFileSync, mkdirSync, writeFileSync, existsSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, '../..');
const args = process.argv.slice(2);
const opt = (k, d) => {
  const i = args.indexOf(k);
  return i >= 0 ? args[i + 1] : d;
};
const wasmPath = path.resolve(opt('--wasm', path.join(root, 'target/wasm32-unknown-unknown/release/underpaint_wasm.wasm')));
const out = path.resolve(opt('--out', path.join(root, 'out/smoke')));
const browserPath = opt('--browser', process.env.UP_CHROMIUM || '');
const esbuild = createRequire(path.join(root, 'editor/package.json'))('esbuild');
const { chromium } = createRequire(path.join(root, 'oracle/package.json'))('playwright-core');

const bundle = await esbuild.build({ entryPoints: [path.join(here, 'page.ts')], bundle: true, format: 'esm', target: 'es2022', write: false, logLevel: 'error' });
const js = bundle.outputFiles[0].text;
const html = '<!doctype html><meta charset="utf-8"><body style="margin:0;background:#fff"><script type="module" src="/page.js"></script>';
const server = http.createServer((q, r) => {
  const u = new URL(q.url, 'http://x');
  if (u.pathname === '/') {
    r.writeHead(200, { 'content-type': 'text/html' });
    return r.end(html);
  }
  if (u.pathname === '/page.js') {
    r.writeHead(200, { 'content-type': 'text/javascript' });
    return r.end(js);
  }
  if (u.pathname === '/underpaint.wasm') {
    r.writeHead(200, { 'content-type': 'application/wasm' });
    return r.end(readFileSync(wasmPath));
  }
  if (u.pathname === '/icons/phosphor.z') {
    r.writeHead(200);
    return r.end(readFileSync(path.join(root, 'assets/icons/phosphor.z')));
  }
  if (u.pathname.startsWith('/files/')) {
    const p = path.resolve(root, decodeURIComponent(u.pathname.slice(7)));
    if (!p.startsWith(root + path.sep) || !existsSync(p)) {
      r.writeHead(404);
      return r.end();
    }
    r.writeHead(200);
    return r.end(readFileSync(p));
  }
  r.writeHead(404);
  r.end();
});
await new Promise((res) => server.listen(0, '127.0.0.1', res));
const port = server.address().port;
const browser = await chromium.launch({ headless: true, executablePath: browserPath || undefined });
try {
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 } });
  page.on('console', (m) => {
    if (m.type() === 'error') console.error('console:', m.text());
  });
  page.on('pageerror', (e) => console.error('pageerror:', e.message));
  await page.goto(`http://127.0.0.1:${port}/`);
  await page.waitForFunction(() => window.__smoke !== undefined);
  const res = await page.evaluate(() => window.__smoke);
  mkdirSync(out, { recursive: true });
  for (const id of ['login', 'page12']) {
    const url = await page.evaluate((i) => document.getElementById(i)?.toDataURL('image/png') ?? '', id);
    if (url) writeFileSync(path.join(out, `canvas-${id}.png`), Buffer.from(url.split(',')[1], 'base64'));
  }
  if (res.core_png_b64) {
    writeFileSync(path.join(out, 'core-login.png'), Buffer.from(res.core_png_b64, 'base64'));
    delete res.core_png_b64;
  }
  res.browser = browser.version();
  writeFileSync(path.join(out, 'result.json'), JSON.stringify(res, null, 2));
  console.log(JSON.stringify(res, null, 2));
  if (res.error) process.exitCode = 1;
} finally {
  await browser.close();
  server.close();
}
