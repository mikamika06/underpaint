import { chromium } from 'playwright-core';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, writeFileSync, readdirSync, statSync, copyFileSync } from 'node:fs';
import { join, resolve, dirname, basename } from 'node:path';
import { tmpdir } from 'node:os';
import { fileURLToPath } from 'node:url';
import { performance } from 'node:perf_hooks';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');
const bin = process.env.UNDERPAINT || join(root, 'target', 'release', process.platform === 'win32' ? 'underpaint.exe' : 'underpaint');
const args = process.argv.slice(2);
const files = [];
for (const p of (args.length ? args : [join(root, 'demo', 'login.up')])) {
  if (statSync(p).isDirectory()) { for (const f of readdirSync(p).sort()) if (f.endsWith('.up')) files.push(join(p, f)); }
  else files.push(p);
}
const work = mkdtempSync(join(tmpdir(), 'underpaint-bench-'));
copyFileSync(join(root, 'assets', 'fonts', 'InterVariable.ttf'), join(work, 'InterVariable.ttf'));
const med = a => { const s = [...a].sort((x, y) => x - y); return s[Math.floor(s.length / 2)]; };
const time = f => { const t = performance.now(); f(); return performance.now() - t; };
const atime = async f => { const t = performance.now(); await f(); return performance.now() - t; };
const N_CLI = Number(process.env.N_CLI || 10), N_COLD = Number(process.env.N_COLD || 5), N_WARM = Number(process.env.N_WARM || 10);
const rows = [];
const warmBrowser = await chromium.launch({ headless: true });
const warmPage = await warmBrowser.newPage({ deviceScaleFactor: 1 });
for (const file of files) {
  const lay = JSON.parse(execFileSync(bin, ['layout', file]).toString());
  const scr = Array.isArray(lay) ? lay[0] : lay;
  const html = join(work, basename(file, '.up') + '.html');
  execFileSync(bin, ['html', file, '--screen', scr.screen, '--font-url', 'InterVariable.ttf', '-o', html]);
  const png = join(work, 'ml.png');
  const cliRender = med(Array.from({ length: N_CLI }, () => time(() => execFileSync(bin, ['render', file, '--screen', scr.screen, '-o', png, '--scale', '1']))));
  const cliCheck = med(Array.from({ length: N_CLI }, () => time(() => { try { execFileSync(bin, ['check', file, '--screen', scr.screen, '--json']); } catch (e) {} })));
  const inproc = JSON.parse(execFileSync(bin, ['bench', file, '-n', '30']).toString());
  const viewport = { width: Math.ceil(scr.w), height: Math.ceil(scr.h) };
  const shot = async (page) => {
    await page.goto('file://' + html);
    await page.evaluate(() => document.fonts.ready);
    const ok = await page.evaluate(() => document.fonts.check('16px MLInter'));
    if (!ok) throw new Error('font did not load in Chromium');
    await page.locator('[data-p]').first().screenshot({ path: join(work, 'cr.png') });
  };
  const cold = [];
  for (let i = 0; i < N_COLD; i++) {
    cold.push(await atime(async () => {
      const b = await chromium.launch({ headless: true });
      const p = await b.newPage({ viewport, deviceScaleFactor: 1 });
      await shot(p);
      await b.close();
    }));
  }
  await warmPage.setViewportSize(viewport);
  await shot(warmPage);
  const warm = [];
  for (let i = 0; i < N_WARM; i++) warm.push(await atime(() => shot(warmPage)));
  const row = {
    file: basename(file), nodes: scr.nodes.length,
    underpaint_cli_render_ms: +cliRender.toFixed(1), underpaint_cli_check_ms: +cliCheck.toFixed(1),
    underpaint_inprocess_ms: +inproc.median_total_ms.toFixed(2), underpaint_render_ms: +inproc.median_render_ms.toFixed(2), underpaint_png_encode_ms: +inproc.median_png_encode_ms.toFixed(2),
    chromium_cold_ms: +med(cold).toFixed(1), chromium_warm_ms: +med(warm).toFixed(1),
  };
  rows.push(row);
  console.log(JSON.stringify(row));
}
await warmBrowser.close();
const binSize = statSync(bin).size;
const summary = {
  screens: rows.length,
  binary_bytes: binSize,
  median_underpaint_cli_render_ms: med(rows.map(r => r.underpaint_cli_render_ms)),
  median_underpaint_cli_check_ms: med(rows.map(r => r.underpaint_cli_check_ms)),
  median_underpaint_inprocess_ms: med(rows.map(r => r.underpaint_inprocess_ms)),
  median_chromium_cold_ms: med(rows.map(r => r.chromium_cold_ms)),
  median_chromium_warm_ms: med(rows.map(r => r.chromium_warm_ms)),
};
console.log(JSON.stringify(summary));
writeFileSync(join(here, 'bench-last.json'), JSON.stringify({ summary, rows, when: new Date().toISOString(), host: process.platform + '-' + process.arch }, null, 1));
