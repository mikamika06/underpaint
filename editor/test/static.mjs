import { mkdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { serve, launch, settle, here } from './lib.mjs';

const outDir = process.argv[2] ?? join(here, 'out', 'static');
mkdirSync(outDir, { recursive: true });
const { srv, url } = await serve();
const browser = await launch();
const ctx = await browser.newContext({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, acceptDownloads: true });
const page = await ctx.newPage();
const errors = [];
page.on('pageerror', (e) => errors.push(String(e)));
let failed = 0;
const check = (cond, msg) => {
  console.log(`${cond ? 'ok  ' : 'FAIL'} ${msg}`);
  if (!cond) failed++;
};

await page.goto(url);
await page.waitForFunction(() => window.__upBoot && window.__up?.store.tree.value);
const first = await page.evaluate(() => ({ mode: window.__upBoot.mode, name: window.__up.store.active.value?.name, demos: window.__up.store.demos.value.length }));
check(first.mode === 'static' && first.demos > 0 && !!first.name, `static build opens a bundled demo (${first.name}, ${first.demos} demos)`);

await page.evaluate(() => {
  const { store } = window.__up;
  const n = store.tree.value.nodes.find((x) => x.name === 'help');
  store.apply([{ op: 'text', id: n.id, text: 'Saved locally' }]);
});
await settle(page, 700);
await page.reload();
await page.waitForFunction(() => window.__upBoot && window.__up?.store.tree.value);
const persisted = await page.evaluate(() => window.__up.store.text().includes('"Saved locally"'));
check(persisted, 'edit survives a reload (localStorage)');

await page.locator('.canvas-host').click({ position: { x: 5, y: 5 } }).catch(() => {});
const dl = page.waitForEvent('download', { timeout: 5000 }).catch(() => null);
await page.keyboard.press('Meta+s');
const d = await dl;
const file = d ? join(outDir, d.suggestedFilename()) : null;
if (d) await d.saveAs(file);
const body = file ? readFileSync(file, 'utf8') : '';
check(!!d && body.includes('"Saved locally"') && /^screen /m.test(body), `Cmd+S downloads the document (${d?.suggestedFilename() ?? 'none'}, ${body.length} bytes)`);
if (errors.length) console.log('page errors:', errors);
await browser.close();
srv.close();
process.exit(failed ? 1 : 0);
