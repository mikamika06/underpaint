import { spawn } from 'node:child_process';
import { mkdtempSync, mkdirSync, readFileSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { serve, launch, settle, here } from './lib.mjs';

const outDir = process.argv[2] ?? join(here, 'out', 'kit-panels');
mkdirSync(outDir, { recursive: true });
const root = resolve(here, '..', '..');
const target = process.env.CARGO_TARGET_DIR ?? join(root, 'target');
const bin = process.env.UNDERPAINT ?? join(target, 'release', 'underpaint');

function tokensOf(text) {
  const out = new Map();
  let inside = false;
  for (const line of text.split('\n')) {
    if (/^tokens\b/.test(line)) inside = true;
    else if (!/^ /.test(line)) inside = false;
    else if (inside) {
      const [name, ...values] = line.trim().split(/\s+/);
      out.set(name, values);
    }
  }
  return out;
}

const kitTokens = tokensOf(readFileSync(join(root, 'kit', 'kit.up'), 'utf8'));

const DOCS = [
  { file: '06-sleep.up', theme: 'sage', screenMode: 0, probes: [['deep', 'accent'], ['card', 'surface'], ['hi', 'ink']], flip: 'bg' },
  { file: '01-wallet.up', theme: 'onyx', screenMode: 1, probes: [['sp1', 'accent'], ['vault', 'surface'], ['account', 'muted']], flip: 'surface' },
];

let failed = 0;
let passed = 0;
function check(cond, msg) {
  console.log(`${cond ? 'ok  ' : 'FAIL'} ${msg}`);
  if (cond) passed++;
  else failed++;
}

async function step(label, fn) {
  try {
    await fn();
  } catch (e) {
    check(false, `${label}: ${String(e.message ?? e).split('\n')[0]}`);
  }
}

const hex = (rgb) => {
  const m = rgb?.match(/rgba?\((\d+), (\d+), (\d+)/);
  return m ? '#' + m.slice(1, 4).map((x) => Number(x).toString(16).padStart(2, '0')).join('').toUpperCase() : String(rgb);
};

async function run(browser, host, doc, url, saved) {
  const tag = `${host} ${doc.file}`;
  const source = readFileSync(join(root, 'kit', 'showcase', doc.file), 'utf8');
  const theme = tokensOf(readFileSync(join(root, 'kit', 'themes', `${doc.theme}.up`), 'utf8'));
  const value = (name, mode) => {
    const v = theme.get(name) ?? kitTokens.get(name);
    return (v[mode] ?? v[0]).toUpperCase().slice(0, 7);
  };
  const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 });
  const page = await ctx.newPage();
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  page.setDefaultTimeout(5000);
  await page.goto(url);
  if (host === 'static') {
    await page.waitForFunction(() => window.__upBoot && window.__up && window.__upOpenText);
    await page.evaluate((t) => window.__upOpenText(t), source);
  }
  await page.waitForFunction(() => window.__up?.store.tree.value);
  await page.evaluate(() => window.__up.store.fitAll(false));
  await settle(page, 500);
  const text = () => page.evaluate(() => window.__up.store.text());
  const before = await text();
  await page.screenshot({ path: join(outDir, `${host}-${doc.file}-page.png`) });

  await step(`${tag} design panel`, async () => {
    for (const [node, token] of doc.probes) {
      await page.evaluate((node) => {
        const { store } = window.__up;
        const n = store.tree.value.nodes.find((x) => x.name === node && !x.sub);
        store.select([{ id: n.id }]);
      }, node);
      await settle(page, 250);
      const row = await page.evaluate(() => {
        const s = [...document.querySelectorAll('.up-section')].find((s) => s.querySelector('.up-section-title')?.textContent === 'Fill');
        const r = s?.querySelector('.up-paintrow');
        const label = r?.querySelector('.up-paintrow-label');
        const i = r?.querySelector('.up-paintrow-swatch i');
        return r ? { label: label.textContent, token: label.classList.contains('is-token'), bg: getComputedStyle(i).backgroundColor, img: getComputedStyle(i).backgroundImage } : null;
      });
      const shown = row ? hex(/rgb/.test(row.img) ? row.img : row.bg) : 'none';
      const want = value(token, doc.screenMode);
      check(!!row && row.token && row.label === token && shown === want, `${tag} design panel ${node}: $${token} ${want} (label ${row?.label ?? 'none'}, swatch ${shown})`);
    }
    await page.screenshot({ path: join(outDir, `${host}-${doc.file}-design.png`) });
  });

  await step(`${tag} colours on this page`, async () => {
    await page.evaluate(() => window.__up.store.select([]));
    await settle(page, 250);
    const chips = await page.evaluate(() =>
      [...document.querySelectorAll('.up-swatch-chip')].map((c) => ({ tip: c.dataset.tip, kit: c.hasAttribute('data-kit'), bg: getComputedStyle(c.querySelector('i')).backgroundColor })),
    );
    for (const [, token] of doc.probes) {
      const want = value(token, doc.screenMode);
      const chip = chips.find((c) => c.tip?.startsWith(`$${token} ·`));
      check(!!chip && chip.kit && hex(chip.bg) === want, `${tag} colours on this page: $${token} ${want} from kit (${chip ? `${chip.tip}, kit ${chip.kit}, ${hex(chip.bg)}` : `missing among ${chips.length}`})`);
    }
    await page.screenshot({ path: join(outDir, `${host}-${doc.file}-colours.png`) });
  });

  await step(`${tag} assets`, async () => {
    await page.evaluate(() => window.__up.store.actions.value.find((a) => a.id === 'show-assets').run());
    await settle(page, 1500);
    await page.screenshot({ path: join(outDir, `${host}-${doc.file}-assets.png`) });
    const a = await page.evaluate(() => {
      const kit = (s) => document.querySelectorAll(s).length;
      return {
        sets: kit('.up-as-set'),
        kitSets: kit('.up-as-set[data-kit]'),
        tokens: kit('.up-as-token[data-token][data-kit]'),
        accent: !!document.querySelector('.up-as-token[data-token="accent"][data-kit]'),
        styles: kit('.up-as-token[data-style][data-kit]'),
        headline: !!document.querySelector('.up-as-token[data-style="headline"][data-kit]'),
        editable: [...document.querySelectorAll('.up-as-token[data-kit]')].filter((t) => t.querySelector('button.up-as-swatch:not([disabled]), input:not([disabled])')).length,
        badge: [...document.querySelectorAll('.up-as-set[data-kit] .up-as-set-head')].some((h) => /Badge/.test(h.textContent) && /kit/i.test(h.textContent)),
      };
    });
    check(a.kitSets === 34 && a.sets === 34, `${tag} assets: 34 kit components (${a.kitSets} marked kit of ${a.sets})`);
    check(a.badge, `${tag} assets: component heads say kit`);
    check(a.tokens > 30 && a.accent, `${tag} assets: kit colour tokens (${a.tokens} marked kit, accent ${a.accent})`);
    check(a.styles >= 14 && a.headline, `${tag} assets: kit type styles (${a.styles}, headline ${a.headline})`);
    check(a.tokens > 0 && a.editable === 0, `${tag} assets: kit tokens read-only (${a.editable} editable)`);
  });

  await step(`${tag} preview`, async () => {
    const t0 = Date.now();
    await page.waitForFunction(() => document.querySelectorAll('.up-as-tile img').length >= 34, null, { timeout: 30000 });
    check(true, `${tag} assets: component previews drawn (${await page.locator('.up-as-tile img').count()} tiles after ${Date.now() - t0} ms more)`);
    await page.screenshot({ path: join(outDir, `${host}-${doc.file}-previews.png`) });
  });

  await step(`${tag} insert`, async () => {
    const tile = page.locator('.up-as-tile[data-source="Badge"]').first();
    await tile.scrollIntoViewIfNeeded();
    await tile.click();
    await settle(page, 900);
    const after = await text();
    const a = before.split('\n');
    const b = after.split('\n');
    let i = 0;
    while (i < a.length && a[i] === b[i]) i++;
    const one = b.length === a.length + 1 && b.slice(i + 1).join('\n') === a.slice(i).join('\n');
    check(one && b[i].trim() === 'Badge', `${tag} insert: one instance line (${b.length - a.length} lines added: ${JSON.stringify(b[i]?.trim())})`);
    check(!/^(component|tokens|styles)\b/m.test(after), `${tag} insert: no definition copied into the document`);
    if (saved) {
      await page.waitForFunction(() => !window.__up.store.dirty.value);
      await page.waitForTimeout(300);
      const disk = saved();
      check(disk === after && !/^component\b/m.test(disk), `${tag} insert: saved file is the author's text (${disk.split('\n').length} lines)`);
    }
    await page.evaluate(() => window.__up.store.actions.value.find((a) => a.id === 'undo')?.run());
  });

  await step(`${tag} mode switch`, async () => {
    await page.evaluate(() => window.__up.store.select([]));
    await settle(page, 250);
    const read = () =>
      page.evaluate((name) => {
        const i = document.querySelector(`.up-as-token[data-token="${name}"] .up-as-swatch i`);
        return { sw: i ? getComputedStyle(i).backgroundColor : null, bg: JSON.stringify(window.__up.store.tree.value.nodes.filter((n) => !n.sub).map((n) => n.fills)) };
      }, doc.flip);
    const seen = [];
    for (const [k, mode] of [[0, 'light'], [1, 'dark']]) {
      const button = page.locator('.up-tb-mode button').nth(k);
      await button.click();
      await settle(page, 400);
      const got = await read();
      seen.push(got);
      check(hex(got.sw) === value(doc.flip, k), `${tag} top bar ${mode}: kit $${doc.flip} is ${value(doc.flip, k)} (${hex(got.sw)})`);
    }
    if (doc.screenMode === 0) check(seen[0].bg !== seen[1].bg, `${tag} top bar: the canvas follows the switch`);
    else check(seen[0].bg === seen[1].bg, `${tag} top bar: a screen with mode= keeps its own mode`);
  });

  check(!errors.length, `${tag}: no page errors${errors.length ? ` (${errors[0]})` : ''}`);
  await ctx.close();
}

const browser = await launch();
const dir = mkdtempSync(join(tmpdir(), 'up-kit-'));
let server = null;
const files = await serve();
try {
  for (const d of DOCS) writeFileSync(join(dir, d.file), readFileSync(join(root, 'kit', 'showcase', d.file), 'utf8'));
  server = spawn(bin, ['open', dir, '--serve'], { stdio: ['ignore', 'pipe', 'pipe'] });
  let log = '';
  server.stdout.on('data', (d) => (log += d));
  server.stderr.on('data', (d) => (log += d));
  let url = null;
  for (let i = 0; i < 100 && !url; i++) {
    url = log.match(/http:\/\/127\.0\.0\.1:\d+\/?/)?.[0] ?? null;
    if (!url) await new Promise((r) => setTimeout(r, 100));
  }
  check(!!url, `server started (${url ?? log})`);
  for (const d of DOCS) await step(`served ${d.file}`, () => run(browser, 'served', d, `${url}?file=${d.file}`, () => readFileSync(join(dir, d.file), 'utf8')));
  for (const d of DOCS) await step(`static ${d.file}`, () => run(browser, 'static', d, `${files.url}?blank=1`, null));
} finally {
  await browser.close();
  files.srv.close();
  server?.kill('SIGTERM');
  rmSync(dir, { recursive: true, force: true });
}
console.log(`${passed} ok, ${failed} failed; screenshots in ${outDir}`);
process.exit(failed ? 1 : 0);
