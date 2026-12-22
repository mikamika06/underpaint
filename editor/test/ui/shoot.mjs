import { mkdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { serve } from './serve.mjs';

const here = dirname(fileURLToPath(import.meta.url));

export async function withPages(fn, opts = {}) {
  const { chromium } = await import(process.env.PW_CORE ?? 'playwright-core');
  const outDir = process.env.SHOTS ?? join(here, 'shots');
  mkdirSync(outDir, { recursive: true });
  const srv = await serve(join(here, 'out'));
  const browser = await chromium.launch({ headless: true });
  const errors = [];
  try {
    for (const theme of opts.themes ?? ['light', 'dark']) {
      const ctx = await browser.newContext({ viewport: opts.viewport ?? { width: 1440, height: 900 }, deviceScaleFactor: opts.scale ?? 2, colorScheme: theme, hasTouch: !!opts.touch, isMobile: !!opts.mobile });
      await ctx.addInitScript((t) => localStorage.setItem('underpaint.theme', t), theme);
      const page = await ctx.newPage();
      page.on('pageerror', (e) => errors.push(`${theme}: ${e.message}`));
      page.on('console', (m) => m.type() === 'error' && errors.push(`${theme} console: ${m.text()}`));
      const shot = (name, o = {}) => page.screenshot({ path: join(outDir, `${name}-${theme}.png`), ...o });
      await fn({ page, theme, shot, url: srv.url, outDir });
      await ctx.close();
    }
  } finally {
    await browser.close();
    srv.close();
  }
  console.log(errors.length ? `ERRORS\n${errors.join('\n')}` : 'no page errors');
  return errors;
}
