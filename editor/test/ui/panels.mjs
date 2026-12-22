import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { serve } from './serve.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const dist = join(here, '..', '..', 'dist');
const wallet = readFileSync(join(here, 'docs', 'wallet.up'), 'utf8');
const { chromium } = await import(process.env.PW_CORE ?? 'playwright-core');
const srv = await serve(dist);
const browser = await chromium.launch({ headless: true });
const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, acceptDownloads: true });
await ctx.addInitScript((w) => {
  localStorage.setItem('underpaint:file:wallet.up', w);
  localStorage.setItem('underpaint:last', 'wallet.up');
  Object.defineProperty(navigator, 'clipboard', { value: { writeText: async (t) => { window.__copied = t; } }, configurable: true });
}, wallet);
const p = await ctx.newPage();
const errors = [];
p.on('pageerror', (e) => errors.push(e.message));
await p.goto(`${srv.url}/`);
await p.waitForFunction(() => window.__upBoot);
await p.waitForTimeout(300);
await p.evaluate(() => {
  window.__ops = [];
  window.__up.store.on('applied', (e) => window.__ops.push(JSON.stringify(e.ops)));
  window.__up.store.on('error', (e) => window.__ops.push('error ' + e.message));
});

const results = [];
const text = () => p.evaluate(() => window.__up.store.text());
const line = async (re) => (await text()).split('\n').find((l) => re.test(l)) ?? '';
const sel = (path) =>
  p.evaluate((path) => {
    const { store } = window.__up;
    const n = store.tree.value.nodes.find((x) => x.path === path);
    if (!n) throw new Error('no node ' + path);
    store.select([{ id: n.id, sub: n.sub }]);
  }, path);
async function check(name, fn, expect) {
  try {
    const got = await fn();
    const ok = expect instanceof RegExp ? expect.test(got) : expect(got);
    results.push({ name, ok, got: String(got).trim().slice(0, 160) });
  } catch (e) {
    results.push({ name, ok: false, got: 'threw: ' + e.message.split('\n')[0] });
  }
}
async function field(name, value) {
  const f = p.locator(`[data-panel="right"] input[name="${name}"]`).first();
  await f.click();
  await f.fill(value);
  await f.press('Enter');
  await p.waitForTimeout(80);
}

async function health(text) {
  return p.evaluate(async (text) => {
    const { store } = window.__up;
    const d = store.core.value.open(text);
    const bad = [];
    try {
      for (const pg of d.pages()) {
        const t = d.renderTree(pg.id, null);
        for (const n of t.nodes) if (n.shape?.missing) bad.push(`missing icon at ${n.path}`);
        for (const f of t.frames) for (const x of d.check(f).defects ?? []) if (x.check === 'syntax' || x.check === 'missing-image') bad.push(`${x.check} ${x.path}: ${x.message}`);
      }
    } finally {
      d.close();
    }
    return bad.length ? bad.join('; ') : 'clean';
  }, text);
}

await check('health check flags an unknown icon and an unknown kind', () => health('screen S w=200 h=200\n  col page pad=16\n    icon "no-such-icon-xyz" size=20\n    blobshape e w=20 h=20\n'), (s) => /no-such-icon-xyz|missing icon/.test(s) && /blobshape/.test(s));

await check('wallet.up renders with no syntax defects or missing icons', () => health(wallet), /^clean$/);

for (const demo of await p.evaluate(() => window.__up.store.demos.value)) {
  await check(`bundled demo ${demo.name} renders with no syntax defects or missing icons`, async () => {
    const t = await p.evaluate(async (path) => (await fetch(path)).text(), demo.path);
    return health(t);
  }, /^clean$/);
}

await check('gap field writes gap=12', async () => {
  await sel('Home/page/balance');
  await field('gap', '12');
  return line(/^\s+col balance /);
}, /\bgap=12\b/);

await check('radius arithmetic +8 gives radius=32', async () => {
  await field('radius', '+8');
  return line(/^\s+col balance /);
}, /\bradius=32\b/);

await check('padding field writes px', async () => {
  await p.locator('[data-panel="right"] .up-field:has([data-tip="Horizontal padding"]) input, [data-panel="right"] [data-tip="Horizontal padding"] input').first().fill('30');
  await p.keyboard.press('Enter');
  await p.waitForTimeout(80);
  return line(/^\s+col balance /);
}, /\b(px=30|pad=24,30)\b/);

await check('direction button turns col into row', async () => {
  await p.click('[data-panel="right"] button[aria-label="Horizontal layout"]');
  await p.waitForTimeout(80);
  return line(/\bbalance\b/);
}, /^\s+row balance /);

await check('alignment grid writes align=center', async () => {
  const cells = p.locator('[data-panel="right"] .up-align-cell');
  await cells.nth(4).click();
  await p.waitForTimeout(80);
  return line(/\bbalance\b/);
}, /\balign=center\b/);

await check('opacity 50 writes opacity=0.5', async () => {
  await field('opacity', '50');
  return line(/\bbalance\b/);
}, /\bopacity=0\.5\b/);

await check('fill token menu writes fill=$teal', async () => {
  await p.click('[data-panel="right"] [data-tip="Colour tokens"]');
  await p.click('.up-menu-item:has-text("teal")');
  await p.waitForTimeout(80);
  return line(/\bbalance\b/);
}, /\bfill=\$teal\b/);

await check('text size field writes size=40', async () => {
  await sel('Home/page/balance/amount');
  await p.waitForTimeout(80);
  await field('size', '40');
  return line(/^ {8}text amount /);
}, /\bsize=40\b/);

await check('weight select writes weight=600', async () => {
  await p.click('[data-panel="right"] .up-select:has-text("Bold")');
  await p.click('.up-option:has-text("Semibold")');
  await p.waitForTimeout(80);
  return line(/^ {8}text amount /);
}, /\bweight=600\b/);

await check('text content edit writes the new string', async () => {
  const ta = p.locator('[data-panel="right"] textarea[aria-label="Text content"]');
  await ta.fill('$9,999.00');
  await ta.press('Enter');
  await p.waitForTimeout(80);
  return line(/^ {8}text amount /);
}, /"\$9,999\.00"/);

await check('instance variant select writes variant=ghost', async () => {
  await sel('Home/page/actions/request');
  await p.waitForTimeout(80);
  await p.click('[data-panel="right"] .up-row:has-text("variant") .up-select');
  await p.click('.up-option:has-text("ghost")');
  await p.waitForTimeout(80);
  return line(/Button request /);
}, /\bvariant=ghost\b/);

await check('layer rename by double click', async () => {
  await sel('Home/page/top');
  await p.waitForTimeout(120);
  await p.dblclick('[data-panel="left"] .up-tree-row:has-text("top") .up-tree-label');
  const input = p.locator('[data-panel="left"] .up-tree input');
  await input.waitFor();
  await input.fill('header');
  await input.press('Enter');
  await p.waitForTimeout(80);
  return line(/\bheader\b/);
}, /^\s+row header /);

await check('layer hide toggle writes visible=false', async () => {
  await p.hover('[data-panel="left"] .up-tree-row:has-text("header")');
  await p.click('[data-panel="left"] .up-tree-row:has-text("header") [data-tip="Hide"]');
  await p.waitForTimeout(80);
  return line(/row header /);
}, /\bvisible=false\b/);

await check('layer show toggle removes visible=false', async () => {
  await p.click('[data-panel="left"] .up-tree-row:has-text("header") [data-tip="Show"]');
  await p.waitForTimeout(80);
  return line(/row header /);
}, (l) => /row header /.test(l) && !/visible=/.test(l));

await check('layer drag moves list above actions', async () => {
  const src = p.locator('[data-panel="left"] .up-tree-row:has-text("list")').first();
  const dst = p.locator('[data-panel="left"] .up-tree-row:has-text("actions")').first();
  const a = await src.boundingBox();
  const b = await dst.boundingBox();
  await p.mouse.move(a.x + 60, a.y + a.height / 2);
  await p.mouse.down();
  await p.mouse.move(a.x + 60, a.y - 10, { steps: 4 });
  await p.mouse.move(b.x + 60, b.y + 3, { steps: 6 });
  if (process.env.DRAG_SHOT) await p.screenshot({ path: process.env.DRAG_SHOT });
  await p.mouse.up();
  await p.waitForTimeout(120);
  const t = await text();
  const last = await p.evaluate(() => window.__ops.slice(-2).join(' | '));
  return `list@${t.indexOf('col list')} actions@${t.indexOf('row actions')} ${last}`;
}, (s) => {
  const [l, a] = s.match(/@(\d+)/g).map((x) => Number(x.slice(1)));
  return l > 0 && a > 0 && l < a;
});

await check('checks badge counts defects', async () => {
  await p.waitForTimeout(500);
  return p.locator('[data-panel="topbar"] .up-tb-checks').innerText();
}, /\d+/);

await check('check Fix button sets bell to 44x44', async () => {
  await p.click('.up-tab:has-text("Checks")');
  await p.waitForTimeout(150);
  await p.locator('.up-defect:has-text("bell") .up-defect-fix').first().click();
  await p.waitForTimeout(100);
  return line(/row bell /);
}, (l) => /\bw=44\b/.test(l) && /\bh=44\b/.test(l));

await check('check row click selects the node and zooms', async () => {
  await p.locator('.up-defect:has-text("contrast")').first().click();
  await p.waitForTimeout(400);
  return p.evaluate(() => {
    const { store } = window.__up;
    const s = store.selection.value[0];
    return `${store.activeDefect.value} sel=${s ? store.rnode(s)?.path : ''} zoom=${store.viewport.value.zoom.toFixed(2)}`;
  });
}, /sel=\S+ zoom=/);

await check('add page writes page "Page 3"', async () => {
  await p.click('.up-tab:has-text("Design")');
  await p.click('[data-panel="left"] [data-tip="Add page"]');
  await p.waitForTimeout(80);
  return line(/^page "Page 3"/);
}, /^page "Page 3"/);

await check('back to Mobile page', async () => {
  await p.click('[data-panel="left"] .up-page:has-text("Mobile")');
  await p.waitForTimeout(80);
  return p.evaluate(() => window.__up.store.pages.value.find((x) => x.id === window.__up.store.page.value)?.name);
}, /^Mobile$/);

await check('assets tile inserts a ghost Button', async () => {
  await sel('Home/page/actions');
  await p.click('.up-tab:has-text("Assets")');
  await p.waitForTimeout(400);
  await p.locator('.up-as-tile[data-source="Button variant=ghost"]').click();
  await p.waitForTimeout(100);
  const t = await text();
  return (t.match(/Button[^\n]*variant=ghost/g) ?? []).length;
}, (n) => Number(n) >= 2);

await check('component previews rendered by the core', async () => {
  await p.waitForTimeout(600);
  return p.locator('.up-as-tile img').count();
}, (n) => Number(n) >= 2);

await check('icon browser lists only icons the core draws', async () => {
  const srcs = await p.locator('.up-as-icon').evaluateAll((els) => els.map((e) => e.getAttribute('data-source')));
  const doc = `screen S w=400 h=hug\n  col page\n${srcs.map((x) => `    ${x}`).join('\n')}\n`;
  return `${srcs.length} ${await health(doc)}`;
}, /^\d{2,} clean$/);

await check('identical variant previews are merged', async () => {
  return p.locator('.up-as-set:has-text("Button") .up-as-tile').count();
}, (n) => Number(n) >= 1 && Number(n) <= 9);

await check('document mode switch sets dark', async () => {
  await p.click('[data-panel="topbar"] button[aria-label="Dark tokens"]');
  await p.waitForTimeout(100);
  return p.evaluate(() => window.__up.store.mode.value);
}, /^dark$/);

await check('code panel shows .up source of the selection', async () => {
  await p.click('.up-tab:has-text("Layers")');
  await sel('Home/page/balance');
  await p.click('.up-tab:has-text("Code")');
  await p.waitForTimeout(250);
  await p.click('[data-panel="right"] [data-tip="Copy"]');
  await p.waitForTimeout(100);
  return p.evaluate(() => window.__copied ?? '');
}, /^row balance /);

await check('export dialog downloads PNG 2x', async () => {
  await p.click('[data-panel="topbar"] .up-btn-primary');
  await p.waitForTimeout(200);
  const [dl] = await Promise.all([p.waitForEvent('download'), p.click('[data-export-go]')]);
  const path = await dl.path();
  const buf = readFileSync(path);
  const w = buf.readUInt32BE(16);
  const h = buf.readUInt32BE(20);
  return `${dl.suggestedFilename()} ${w}x${h} png=${buf.slice(1, 4).toString()}`;
}, /^Home@2x\.png 786x1704 png=PNG$/);

await check('export dialog downloads the .up source', async () => {
  await p.click('[data-panel="topbar"] .up-btn-primary');
  await p.waitForTimeout(200);
  await p.click('[data-format="up"]');
  const [dl] = await Promise.all([p.waitForEvent('download'), p.click('[data-export-go]')]);
  const body = readFileSync(await dl.path(), 'utf8');
  return `${dl.suggestedFilename()} ${body.includes('row balance') ? 'has-edits' : 'stale'}`;
}, /^wallet\.up has-edits$/);

await check('undo restores the last change', async () => {
  const before = await text();
  await p.evaluate(() => window.__up.store.undo());
  const after = await text();
  return before !== after ? 'changed' : 'same';
}, /^changed$/);

await browser.close();
srv.close();
let pass = 0;
for (const r of results) {
  if (r.ok) pass++;
  console.log(`${r.ok ? 'PASS' : 'FAIL'}  ${r.name}${r.ok ? '' : `\n      got: ${r.got}`}`);
}
console.log(`${pass}/${results.length} passed`);
console.log(errors.length ? `page errors:\n${errors.join('\n')}` : 'no page errors');
process.exit(pass === results.length && !errors.length ? 0 : 1);
