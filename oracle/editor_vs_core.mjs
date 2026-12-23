import { readFileSync, writeFileSync, mkdirSync, readdirSync, existsSync, statSync } from 'node:fs';
import { join, resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');
const lib = await import(join(root, 'editor', 'test', 'lib.mjs'));
const args = process.argv.slice(2);
const opt = (k, d) => {
  const i = args.indexOf(k);
  return i >= 0 ? args[i + 1] : d;
};
const fixture = opt('--fixture', null);
const scale = Number(opt('--scale', '2'));
const out = resolve(opt('--out', join(here, 'out', 'editor-vs-core')));
const ref = opt('--ref', null);
const docs = args.filter((a, i) => !a.startsWith('--') && !(i > 0 && args[i - 1].startsWith('--')));
mkdirSync(out, { recursive: true });

const { srv, url } = await lib.serve();
const browser = await lib.launch();
const rows = [];

async function diffInPage(page, editorUrl, refUrl) {
  return page.evaluate(async ([a, b]) => {
    const load = (u) => new Promise((ok, no) => {
      const im = new Image();
      im.onload = () => ok(im);
      im.onerror = no;
      im.src = u;
    });
    const [ea, eb] = await Promise.all([load(a), load(b)]);
    const w = Math.max(ea.naturalWidth, eb.naturalWidth), h = Math.max(ea.naturalHeight, eb.naturalHeight);
    const px = (im) => {
      const c = document.createElement('canvas');
      c.width = w;
      c.height = h;
      const x = c.getContext('2d');
      x.fillStyle = '#FFFFFF';
      x.fillRect(0, 0, w, h);
      x.drawImage(im, 0, 0);
      return x.getImageData(0, 0, w, h).data;
    };
    const A = px(ea), B = px(eb);
    const c = document.createElement('canvas');
    c.width = w;
    c.height = h;
    const x = c.getContext('2d');
    const D = x.createImageData(w, h);
    let bad = 0, sum = 0, max = 0;
    for (let i = 0; i < A.length; i += 4) {
      const d = Math.max(Math.abs(A[i] - B[i]), Math.abs(A[i + 1] - B[i + 1]), Math.abs(A[i + 2] - B[i + 2]));
      sum += (Math.abs(A[i] - B[i]) + Math.abs(A[i + 1] - B[i + 1]) + Math.abs(A[i + 2] - B[i + 2])) / 3;
      if (d > max) max = d;
      const g = 255 - (255 - (B[i] + B[i + 1] + B[i + 2]) / 3) * 0.25;
      if (d > 25.5) {
        bad++;
        D.data[i] = 255; D.data[i + 1] = 0; D.data[i + 2] = 64; D.data[i + 3] = 255;
      } else if (d > 6) {
        D.data[i] = 255; D.data[i + 1] = 170; D.data[i + 2] = 0; D.data[i + 3] = 255;
      } else {
        D.data[i] = g; D.data[i + 1] = g; D.data[i + 2] = g; D.data[i + 3] = 255;
      }
    }
    x.putImageData(D, 0, 0);
    const n = w * h;
    return { w, h, sizeA: [ea.naturalWidth, ea.naturalHeight], sizeB: [eb.naturalWidth, eb.naturalHeight], bad: bad / n, mean: sum / n / 255, max, diff: c.toDataURL('image/png') };
  }, [editorUrl, refUrl]);
}

const save = (name, dataUrl) => writeFileSync(join(out, name), Buffer.from(dataUrl.split(',')[1], 'base64'));

try {
  if (fixture) {
    const { page } = await lib.openEditor(browser, `${url}?fixture=${fixture}`, { w: 1200, h: 800, dpr: 1 });
    const pngs = JSON.parse(readFileSync(join(lib.dist, 'fixtures', fixture, 'pngs.json'), 'utf8'));
    await page.waitForTimeout(300);
    for (const p of pngs) {
      const editorPng = await page.evaluate(([id, s]) => window.__up.renderFrame(id, s), [p.id, p.scale]);
      const name = await page.evaluate((id) => window.__up.store.rnode({ id })?.name ?? String(id), p.id);
      const r = await diffInPage(page, editorPng, `${url}fixtures/${fixture}/${p.png}`);
      save(`${name}-editor.png`, editorPng);
      save(`${name}-diff.png`, r.diff);
      rows.push({ screen: name, scale: p.scale, size: r.sizeA, ref: r.sizeB, differing: +(r.bad * 100).toFixed(3), mean: +(r.mean * 100).toFixed(3), max: r.max });
    }
  } else {
    for (const doc of docs) {
      const text = readFileSync(doc, 'utf8');
      const { page } = await lib.openEditor(browser, `${url}?blank=1`, { w: 1200, h: 800, dpr: 1, blank: true });
      const assets = {};
      const walk = (dir, rel) => {
        if (!existsSync(dir)) return;
        for (const f of readdirSync(dir)) {
          const p = join(dir, f);
          if (statSync(p).isDirectory()) walk(p, `${rel}${f}/`);
          else if (/\.(png|jpe?g|webp|gif|svg)$/i.test(f)) assets[`${rel}${f}`] = readFileSync(p).toString('base64');
        }
      };
      walk(dirname(resolve(doc)), '');
      await page.evaluate((m) => window.__upAssets(m), assets);
      const frames = await page.evaluate(async (text) => window.__upOpenText(text), text);
      await page.waitForFunction(() => window.__up.store.tree.value.nodes.every((n) => !n.image || !n.image.error || !/not loaded/.test(n.image.error)), null, { timeout: 4000 }).catch(() => {});
      for (let i = 0; i < 3; i++) {
        await page.evaluate((ids) => ids.map((id) => window.__up.corePng(id, 1)), frames);
        await page.evaluate(() => window.__up.store.core.value.ready?.());
        await page.waitForTimeout(700);
      }
      for (const f of frames) {
        const pair = await page.evaluate(([id, s]) => ({ editor: window.__up.renderFrame(id, s), core: window.__up.corePng(id, s), name: window.__up.store.rnode({ id })?.name ?? String(id) }), [f, scale]);
        if (!pair.core) continue;
        const r = await diffInPage(page, pair.editor, pair.core);
        const base = `${doc.split('/').pop().replace(/\.up$/, '')}-${pair.name}`;
        save(`${base}-editor.png`, pair.editor);
        save(`${base}-core.png`, pair.core);
        save(`${base}-diff.png`, r.diff);
        const row = { screen: base, scale, size: r.sizeA, ref: r.sizeB, differing: +(r.bad * 100).toFixed(3), mean: +(r.mean * 100).toFixed(3), max: r.max };
        if (ref) {
          const name = `${doc.split('/').pop().replace(/\.up$/, '')}@${scale}x.png`;
          const c = await diffInPage(page, pair.core, `data:image/png;base64,${readFileSync(join(ref, name)).toString('base64')}`);
          save(`${base}-cli-diff.png`, c.diff);
          Object.assign(row, { cli_size: c.sizeB, cli_differing: +(c.bad * 100).toFixed(3), cli_mean: +(c.mean * 100).toFixed(3), cli_max: c.max });
        }
        rows.push(row);
      }
      await page.context().close();
    }
  }
} finally {
  await browser.close();
  srv.close();
}
const avg = (k) => rows.reduce((a, r) => a + r[k], 0) / Math.max(1, rows.length);
const summary = { screens: rows.length, mean_differing_pct: +avg('differing').toFixed(3), worst_differing_pct: Math.max(0, ...rows.map((r) => r.differing)), mean_abs_diff_pct: +avg('mean').toFixed(3), rows };
writeFileSync(join(out, 'summary.json'), JSON.stringify(summary, null, 2));
for (const r of rows) console.log(`${r.screen.padEnd(28)} ${String(r.differing).padStart(7)} % px >10%   mean ${r.mean} %   max ${r.max}${ref ? `   core vs cli ${r.cli_differing} % mean ${r.cli_mean} % max ${r.cli_max}` : ''}`);
console.log(`screens ${summary.screens}  mean ${summary.mean_differing_pct} %  worst ${summary.worst_differing_pct} %  mean abs ${summary.mean_abs_diff_pct} %`);
