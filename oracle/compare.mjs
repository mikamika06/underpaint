import { chromium } from 'playwright-core';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, writeFileSync, readdirSync, statSync } from 'node:fs';
import { join, resolve, dirname, basename } from 'node:path';
import { tmpdir } from 'node:os';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');
const bin = process.env.UNDERPAINT || join(root, 'target', 'release', process.platform === 'win32' ? 'underpaint.exe' : 'underpaint');
const tol = Number(process.env.TOL || 1);
const args = process.argv.slice(2);
const verbose = args.includes('-v');
const shotsIdx = args.indexOf('--shots');
const shots = shotsIdx >= 0 ? args[shotsIdx + 1] : null;
const inputs = args.filter((a, i) => !a.startsWith('-') && (shotsIdx < 0 || i !== shotsIdx + 1));
const files = [];
for (const p of (inputs.length ? inputs : [join(here, 'cases')])) {
  if (statSync(p).isDirectory()) {
    for (const f of readdirSync(p).sort()) if (f.endsWith('.up')) files.push(join(p, f));
  } else files.push(p);
}
const work = mkdtempSync(join(tmpdir(), 'underpaint-oracle-'));
const browser = await chromium.launch({ headless: true, args: process.platform === 'linux' ? ['--font-render-hinting=none'] : [] });
const page = await browser.newPage({ deviceScaleFactor: 1 });
let total = 0, within = 0, worst = 0, textTotal = 0, textWithin = 0;
const rows = [];
try {
  for (const file of files) {
    const layouts = JSON.parse(execFileSync(bin, ['layout', file]).toString());
    const list = Array.isArray(layouts) ? layouts : [layouts];
    for (const lay of list) {
      const out = join(work, `${basename(file, '.up')}-${lay.screen}.html`);
      execFileSync(bin, ['html', file, '--screen', lay.screen, '--font-url', 'embed', '-o', out]);
      await page.setViewportSize({ width: Math.ceil(lay.w) + 20, height: Math.ceil(lay.h) + 20 });
      await page.goto('file://' + out);
      await page.evaluate(() => document.fonts.ready);
      const boxes = await page.evaluate(() => {
        const els = [...document.querySelectorAll('[data-p]')];
        const r0 = els[0].getBoundingClientRect();
        const m = {};
        for (const el of els) {
          const r = el.getBoundingClientRect();
          m[el.dataset.p] = { x: r.x - r0.x, y: r.y - r0.y, w: r.width, h: r.height, k: el.dataset.k };
        }
        return m;
      });
      if (shots) await page.locator('[data-p]').first().screenshot({ path: join(shots, `${basename(file, '.up')}-${lay.screen}.chrome.png`) });
      let n = 0, ok = 0, maxErr = 0, maxPath = '';
      const bad = [];
      for (const node of lay.nodes) {
        const b = boxes[node.path];
        if (!b) { bad.push(`${node.path}: missing in browser`); n++; total++; continue; }
        const err = Math.max(Math.abs(b.x - node.x), Math.abs(b.y - node.y), Math.abs(b.w - node.w), Math.abs(b.h - node.h));
        n++; total++;
        if (node.kind === 'text') textTotal++;
        if (err <= tol) { ok++; within++; if (node.kind === 'text') textWithin++; }
        else bad.push(`${node.path}: underpaint ${[node.x, node.y, node.w, node.h].map(v => v.toFixed(2)).join(',')} chrome ${[b.x, b.y, b.w, b.h].map(v => v.toFixed(2)).join(',')}`);
        if (err > maxErr) { maxErr = err; maxPath = node.path; }
      }
      worst = Math.max(worst, maxErr);
      rows.push({ file: basename(file), screen: lay.screen, boxes: n, within: ok, max_err: +maxErr.toFixed(2), worst: maxPath });
      console.log(`${basename(file).padEnd(30)} ${lay.screen.padEnd(14)} ${String(ok).padStart(4)}/${String(n).padEnd(4)} max ${maxErr.toFixed(2)} px  ${maxErr > tol ? maxPath : ''}`);
      if (verbose || bad.length) for (const b of bad.slice(0, verbose ? 100 : 6)) console.log('    ' + b);
    }
  }
} finally {
  await browser.close();
}
const summary = { tolerance_px: tol, screens: rows.length, boxes: total, within, percent: +(100 * within / Math.max(1, total)).toFixed(2), text_boxes: textTotal, text_within: textWithin, worst_px: +worst.toFixed(2) };
console.log(JSON.stringify(summary));
writeFileSync(join(here, 'last-run.json'), JSON.stringify({ summary, rows }, null, 1));
if (within < total || total === 0) process.exitCode = 1;
