import http from 'node:http';
import { createRequire } from 'node:module';
import { mkdirSync, readFileSync, statSync } from 'node:fs';
import { dirname, extname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const repo = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const require = createRequire(join(repo, 'editor', 'package.json'));
const { chromium } = require('playwright-core');

const site = resolve(process.argv[2] ?? join(repo, 'out', 'site'));
const shots = process.argv[3] ? resolve(process.argv[3]) : null;
if (shots) mkdirSync(shots, { recursive: true });
const PREFIX = '/underpaint/';
const TYPES = { '.mp4': 'video/mp4', '.woff2': 'font/woff2', '.xml': 'application/xml', '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.json': 'application/json', '.wasm': 'application/wasm', '.png': 'image/png', '.jpg': 'image/jpeg', '.webp': 'image/webp', '.ttf': 'font/ttf', '.svg': 'image/svg+xml', '.up': 'text/plain', '.md': 'text/markdown', '.txt': 'text/plain' };

const server = http.createServer((req, res) => {
  const path = decodeURIComponent(new URL(req.url, 'http://x').pathname);
  if (!path.startsWith(PREFIX)) return res.writeHead(404).end();
  let file = join(site, path.slice(PREFIX.length));
  try {
    if (statSync(file).isDirectory()) {
      if (!path.endsWith('/')) return res.writeHead(404).end();
      file = join(file, 'index.html');
    }
    const body = readFileSync(file);
    res.writeHead(200, { 'content-type': TYPES[extname(file)] ?? 'application/octet-stream' });
    res.end(body);
  } catch {
    res.writeHead(404).end();
  }
});
await new Promise((ok) => server.listen(0, '127.0.0.1', ok));
const origin = `http://127.0.0.1:${server.address().port}`;
const browser = await chromium.launch({ headless: true });
const failures = [];

async function open(url) {
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
  const page = await context.newPage();
  const errors = [];
  const loaded = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
  page.on('requestfailed', (r) => errors.push(`request failed: ${r.url()}`));
  page.on('response', (r) => (r.status() >= 400 ? errors.push(`${r.status()} ${r.url()}`) : loaded.push(new URL(r.url()).pathname)));
  await page.goto(url, { waitUntil: 'load' });
  return { context, page, errors, loaded };
}

const report = (name, problems) => {
  if (problems.length) failures.push(`${name}: ${problems.slice(0, 5).join(' | ')}`);
  return problems.length === 0;
};

const gallery = await open(`${origin}${PREFIX}gallery/`);
await gallery.page.evaluate(async () => {
  for (const i of document.images) i.loading = 'eager';
  await Promise.all([...document.images].map((i) => i.decode().catch(() => {})));
});
const images = await gallery.page.evaluate(() => [...document.images].map((i) => ({ src: i.getAttribute('src'), ok: i.complete && i.naturalWidth > 0 })));
const links = await gallery.page.evaluate(() => [...document.querySelectorAll('a[href]')].map((a) => ({ href: a.getAttribute('href'), url: a.href, text: a.textContent })));
report('gallery', [...gallery.errors, ...images.filter((i) => !i.ok).map((i) => `image ${i.src}`)]);
if (shots) await gallery.page.screenshot({ path: join(shots, 'gallery.png') });
await gallery.context.close();

let linked = 0;
const internal = links.filter((l) => l.url.startsWith(origin));
for (const l of internal) {
  const r = await fetch(l.url);
  if (r.ok && l.url.startsWith(`${origin}${PREFIX}`)) linked++;
  else failures.push(`link ${l.href}: ${r.status}`);
}

const editorLinks = links.filter((l) => /^(\.\.\/)?editor\/\?doc=/.test(l.href));
let editorOk = 0;
const seen = new Map();
for (const l of editorLinks) {
  if (!seen.has(l.url)) {
    const name = new URL(l.url).searchParams.get('doc');
    const source = readFileSync(join(site, 'editor', 'demo', `${name}.up`), 'utf8');
    const screens = (source.match(/^\s*screen /gm) ?? []).length;
    const photos = [...new Set([...source.matchAll(/lib:([a-z]+-\d+)/g)].map((m) => m[1]))];
    const tab = await open(l.url);
    const problems = [];
    let state = null;
    try {
      await tab.page.waitForFunction(() => window.__upBoot && window.__up?.store.tree.value, null, { timeout: 30000 });
      await tab.page.waitForLoadState('networkidle');
      await tab.page.waitForTimeout(1500);
      state = await tab.page.evaluate(() => ({ name: window.__up.store.active.value?.name, frames: window.__up.store.tree.value.frames.length }));
    } catch (e) {
      problems.push(e.message);
    }
    if (state && state.name !== `${name}.up`) problems.push(`opened ${state.name}`);
    if (state && state.frames !== screens) problems.push(`${state.frames} frames, document has ${screens}`);
    for (const p of photos) if (!tab.loaded.some((u) => u.endsWith(`/editor/library/${p}.jpg`))) problems.push(`photo ${p} not loaded`);
    const fonts = tab.loaded.filter((u) => u.includes('/editor/fonts/')).length;
    if (/font=/.test(source) && !fonts) problems.push('no font fetched');
    problems.push(...tab.errors);
    if (shots) await tab.page.screenshot({ path: join(shots, `editor-${name}.png`) });
    await tab.context.close();
    const ok = report(`editor ${name}`, problems);
    seen.set(l.url, ok);
    console.log(`${ok ? 'ok  ' : 'FAIL'} editor ${name}: ${state?.frames ?? 0}/${screens} frames, ${photos.length} photos, ${fonts} font files`);
  }
  if (seen.get(l.url)) editorOk++;
}

const codeLinks = links.filter((l) => /\/export\/(react|html)\/index\.html$/.test(l.href));
let codeOk = 0;
for (const l of codeLinks) {
  const tab = await open(l.url);
  await tab.page.waitForLoadState('networkidle');
  const state = await tab.page.evaluate(async () => {
    await document.fonts.ready;
    await Promise.all([...document.images].map((i) => i.decode().catch(() => {})));
    return {
      text: document.body.innerText.trim().length,
      broken: [...document.images].filter((i) => !(i.complete && i.naturalWidth > 0)).map((i) => i.getAttribute('src')),
      fonts: [...document.fonts].filter((f) => f.status === 'error').map((f) => f.family),
    };
  });
  const problems = [...tab.errors, ...state.broken.map((s) => `image ${s}`), ...state.fonts.map((f) => `font ${f}`)];
  if (!state.text) problems.push('page is empty');
  if (shots) await tab.page.screenshot({ path: join(shots, `code-${l.href.replace(/^(\.\.\/)+/, '').replace(/\/index\.html$/, '').replace(/\//g, '-')}.png`) });
  await tab.context.close();
  if (report(l.href, problems)) codeOk++;
}

const sitemap = readFileSync(join(site, 'sitemap.xml'), 'utf8');
const pagePaths = [...sitemap.matchAll(/<loc>https:\/\/apps-for-ai-agents\.github\.io\/underpaint\/([^<]*)<\/loc>/g)].map((m) => m[1]);
if (pagePaths.length < 8) failures.push(`sitemap.xml lists ${pagePaths.length} pages`);
let pagesOk = 0;
for (const path of [...pagePaths.filter((p) => !p.startsWith('editor')), '404.html']) {
  for (const viewport of [{ width: 1440, height: 900 }, { width: 390, height: 844 }]) {
    const context = await browser.newContext({ viewport });
    const page = await context.newPage();
    const problems = [];
    page.on('pageerror', (e) => problems.push(String(e)));
    page.on('console', (m) => m.type() === 'error' && problems.push(m.text()));
    page.on('requestfailed', (r) => { if (!/\.mp4$/.test(r.url()) || !/ERR_ABORTED/.test(r.failure()?.errorText ?? '')) problems.push(`request failed: ${r.url()}`); });
    page.on('response', (r) => r.status() >= 400 && problems.push(`${r.status()} ${r.url()}`));
    await page.goto(`${origin}${PREFIX}${path}`, { waitUntil: 'load' });
    await page.evaluate(async () => {
      for (const i of document.images) i.loading = 'eager';
      for (let y = 0; y < document.body.scrollHeight; y += innerHeight * 0.7) { scrollTo(0, y); await new Promise((r) => setTimeout(r, 60)); }
      scrollTo(0, document.body.scrollHeight);
      await new Promise((r) => setTimeout(r, 400));
      await Promise.all([...document.images].map((i) => i.decode().catch(() => {})));
    });
    await page.waitForLoadState('networkidle');
    const state = await page.evaluate(() => ({
      h1: document.querySelectorAll('h1').length,
      title: document.title,
      canonical: document.querySelector('link[rel=canonical]')?.href ?? null,
      broken: [...document.images].filter((i) => !(i.complete && i.naturalWidth > 0)).map((i) => i.getAttribute('src')),
      posters: [...document.querySelectorAll('video[poster]')].map((v) => v.poster),
      overflow: document.documentElement.scrollWidth > innerWidth + 1,
    }));
    for (const p of state.posters) { const r = await fetch(p); if (!r.ok) problems.push(`poster ${p}: ${r.status}`); }
    if (state.h1 !== 1) problems.push(`${state.h1} h1 elements`);
    if (!state.title) problems.push('no title');
    if (path !== '404.html' && state.canonical !== `https://apps-for-ai-agents.github.io/underpaint/${path}`) problems.push(`canonical ${state.canonical}`);
    if (state.overflow) problems.push('page scrolls sideways');
    problems.push(...state.broken.map((b) => `image ${b}`));
    if (shots && viewport.width === 1440) await page.screenshot({ path: join(shots, `page-${path.replace(/\//g, '') || 'home'}.png`) });
    await context.close();
    if (report(`page /${path} at ${viewport.width}x${viewport.height}`, problems)) pagesOk++;
  }
}
console.log(`site pages ${pagesOk}/${(pagePaths.filter((p) => !p.startsWith('editor')).length + 1) * 2} (every page at 1440x900 and 390x844)`);

await browser.close();
server.close();
const imagesOk = images.filter((i) => i.ok).length;
console.log(`gallery images ${imagesOk}/${images.length}`);
console.log(`gallery links ${linked}/${internal.length}, external ${links.length - internal.length}`);
console.log(`open in editor ${editorOk}/${editorLinks.length}`);
console.log(`run the code and HTML exports ${codeOk}/${codeLinks.length}`);
if (!images.length || !editorLinks.length || !codeLinks.length) failures.push('expected images, editor links and export links');
for (const f of failures) console.log(`FAIL ${f}`);
process.exit(failures.length ? 1 : 0);
