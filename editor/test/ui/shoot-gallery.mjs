import { mkdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { serve } from './serve.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const { chromium } = await import(process.env.PW_CORE ?? 'playwright-core');
const outDir = process.env.SHOTS ?? join(here, 'shots');
mkdirSync(outDir, { recursive: true });
const srv = await serve(join(here, 'out'));
const browser = await chromium.launch({ headless: true });
const errors = [];
try {
  for (const theme of ['light', 'dark']) {
    const ctx = await browser.newContext({ viewport: { width: 1640, height: 980 }, deviceScaleFactor: 2, colorScheme: theme });
    await ctx.addInitScript((t) => localStorage.setItem('underpaint.theme', t), theme);
    const page = await ctx.newPage();
    page.on('pageerror', (e) => errors.push(`${theme}: ${e.message}`));
    page.on('console', (m) => m.type() === 'error' && errors.push(`${theme} console: ${m.text()}`));
    await page.goto(`${srv.url}/gallery.html`);
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(250);
    await page.screenshot({ path: join(outDir, `gallery-${theme}.png`) });

    await page.keyboard.press(process.platform === 'darwin' ? 'Meta+k' : 'Control+k');
    await page.waitForTimeout(250);
    await page.keyboard.type('bal');
    await page.waitForTimeout(150);
    await page.screenshot({ path: join(outDir, `palette-${theme}.png`) });
    await page.keyboard.press('Escape');

    const row = page.locator('.up-tree-row', { hasText: 'amount' });
    await row.click({ button: 'right' });
    await page.waitForTimeout(250);
    await page.screenshot({ path: join(outDir, `context-${theme}.png`), clip: { x: 0, y: 0, width: 820, height: 760 } });
    await page.keyboard.press('Escape');

    await page.locator('.up-paintrow-swatch').first().click();
    await page.waitForTimeout(300);
    await page.screenshot({ path: join(outDir, `fillpicker-${theme}.png`), clip: { x: 0, y: 0, width: 820, height: 980 } });
    await page.keyboard.press('Escape');

    await page.locator('.up-select', { hasText: 'Inter' }).click();
    await page.waitForTimeout(250);
    await page.keyboard.type('gro');
    await page.waitForTimeout(150);
    await page.screenshot({ path: join(outDir, `fontpicker-${theme}.png`), clip: { x: 500, y: 0, width: 640, height: 500 } });
    await page.keyboard.press('Escape');

    const btn = page.locator('.up-seg-item[aria-label="Horizontal"]');
    await btn.hover();
    await page.waitForTimeout(700);
    await page.screenshot({ path: join(outDir, `tooltip-${theme}.png`), clip: { x: 280, y: 150, width: 320, height: 260 } });
    await ctx.close();
  }
} finally {
  await browser.close();
  srv.close();
}
console.log(errors.length ? `ERRORS\n${errors.join('\n')}` : 'no page errors');
console.log(outDir);
