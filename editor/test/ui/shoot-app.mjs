import { mkdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { serve } from './serve.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const dist = join(here, '..', '..', 'dist');
const outDir = process.env.SHOTS ?? join(here, 'shots');
mkdirSync(outDir, { recursive: true });
const wallet = readFileSync(join(here, 'docs', 'wallet.up'), 'utf8');
const only = process.argv.slice(2);

const { chromium } = await import(process.env.PW_CORE ?? 'playwright-core');
const srv = await serve(dist);
const browser = await chromium.launch({ headless: true });
const errors = [];

async function page(theme, opts = {}) {
  const ctx = await browser.newContext({ viewport: opts.viewport ?? { width: 1440, height: 900 }, deviceScaleFactor: opts.scale ?? 2, colorScheme: theme, hasTouch: !!opts.mobile, isMobile: !!opts.mobile });
  await ctx.addInitScript(([t, seed]) => {
    localStorage.setItem('underpaint.theme', t);
    if (seed) {
      localStorage.setItem('underpaint:file:wallet.up', seed);
      localStorage.setItem('underpaint:last', 'wallet.up');
    }
  }, [theme, opts.gallery ? null : wallet]);
  const p = await ctx.newPage();
  p.on('pageerror', (e) => errors.push(`${theme}: ${e.message}`));
  p.on('console', (m) => m.type() === 'error' && !/404/.test(m.text()) && errors.push(`${theme} console: ${m.text()}`));
  await p.goto(`${srv.url}/${opts.query ?? ''}`);
  await p.waitForFunction(() => window.__upBoot);
  await p.waitForTimeout(300);
  return { p, ctx };
}

const sel = (p, path) => p.evaluate((path) => {
  const { store } = window.__up;
  const n = store.tree.value.nodes.find((x) => x.path === path);
  if (!n) throw new Error('no node ' + path);
  store.select([{ id: n.id, sub: n.sub }]);
}, path);

const shots = {
  async editor(theme) {
    const { p, ctx } = await page(theme);
    await p.screenshot({ path: join(outDir, `app-empty-${theme}.png`) });
    await sel(p, 'Home/page/balance');
    await p.waitForTimeout(150);
    await p.screenshot({ path: join(outDir, `app-frame-${theme}.png`) });
    await sel(p, 'Home/page/balance/amount');
    await p.waitForTimeout(150);
    await p.screenshot({ path: join(outDir, `app-text-${theme}.png`) });
    await sel(p, 'Home/page/actions/send');
    await p.waitForTimeout(150);
    await p.screenshot({ path: join(outDir, `app-instance-${theme}.png`) });
    await ctx.close();
  },
  async panels(theme) {
    const { p, ctx } = await page(theme);
    await p.waitForTimeout(400);
    await p.click('.up-tab:has-text("Checks")');
    await p.waitForTimeout(200);
    const first = p.locator('.up-check').first();
    if (await first.count()) await first.click();
    await p.waitForTimeout(500);
    await p.screenshot({ path: join(outDir, `app-checks-${theme}.png`) });
    await sel(p, 'Home/page/balance');
    await p.click('.up-tab:has-text("Code")');
    await p.waitForTimeout(300);
    await p.screenshot({ path: join(outDir, `app-code-${theme}.png`) });
    await p.click('.up-tab:has-text("Design")');
    await p.click('.up-tab:has-text("Assets")');
    await p.waitForTimeout(700);
    await p.screenshot({ path: join(outDir, `app-assets-${theme}.png`) });
    await p.click('[data-panel="topbar"] .up-btn-primary');
    await p.waitForTimeout(400);
    await p.screenshot({ path: join(outDir, `app-export-${theme}.png`) });
    await p.keyboard.press('Escape');
    await p.click('.up-tab:has-text("Layers")');
    await p.keyboard.press('Meta+k');
    await p.waitForTimeout(150);
    await p.keyboard.type('send');
    await p.waitForTimeout(200);
    await p.screenshot({ path: join(outDir, `app-palette-${theme}.png`) });
    await p.keyboard.press('Escape');
    await p.click('.up-tree-row:has-text("balance")', { button: 'right' });
    await p.waitForTimeout(200);
    await p.screenshot({ path: join(outDir, `app-context-${theme}.png`) });
    await ctx.close();
  },
  async narrow(theme) {
    const { p, ctx } = await page(theme, { viewport: { width: 900, height: 760 } });
    await sel(p, 'Home/page/balance');
    await p.waitForTimeout(200);
    await p.screenshot({ path: join(outDir, `narrow-frame-${theme}.png`) });
    const ow = await p.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
    console.log(theme, 'narrow 900 px horizontal overflow px:', ow);
    await ctx.close();
  },
  async gallery(theme) {
    const { p, ctx } = await page(theme, { gallery: true });
    await p.waitForTimeout(800);
    await p.screenshot({ path: join(outDir, `app-gallery-${theme}.png`) });
    await ctx.close();
    const ph = await page(theme, { gallery: true, viewport: { width: 390, height: 844 }, scale: 3, mobile: true });
    await ph.p.waitForTimeout(800);
    await ph.p.screenshot({ path: join(outDir, `phone-gallery-${theme}.png`) });
    const ow = await ph.p.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
    console.log(theme, 'phone gallery horizontal overflow px:', ow);
    await ph.p.click('.up-gal-card >> nth=0');
    await ph.p.waitForTimeout(600);
    await ph.p.screenshot({ path: join(outDir, `phone-editor-${theme}.png`) });
    const ow2 = await ph.p.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
    console.log(theme, 'phone editor horizontal overflow px:', ow2);
    await ph.p.click('[data-panel="topbar"] button[aria-label="Menu"]');
    await ph.p.waitForTimeout(200);
    await ph.p.screenshot({ path: join(outDir, `phone-menu-${theme}.png`) });
    await ph.p.click('.up-menu-item:has-text("Layers")');
    await ph.p.waitForTimeout(400);
    await ph.p.screenshot({ path: join(outDir, `phone-layers-${theme}.png`) });
    await ph.ctx.close();
  },
};

for (const [name, fn] of Object.entries(shots)) {
  if (only.length && !only.includes(name)) continue;
  for (const theme of ['light', 'dark']) await fn(theme);
}
await browser.close();
srv.close();
console.log(errors.length ? `ERRORS\n${errors.join('\n')}` : 'no page errors');
