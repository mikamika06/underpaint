import { writeFileSync, mkdirSync } from 'node:fs';
import { join } from 'node:path';
import os from 'node:os';
import { serve, launch, openEditor, settle, here } from './lib.mjs';

const fixture = process.argv[2] ?? 'perf';
const outDir = process.argv[3] ?? join(here, 'out');
mkdirSync(outDir, { recursive: true });

function pct(a, p) {
  const s = [...a].sort((x, y) => x - y);
  return s.length ? s[Math.min(s.length - 1, Math.floor((p / 100) * s.length))] : 0;
}

const { srv, url } = await serve();
const browser = await launch();
const { page, errors } = await openEditor(browser, `${url}?fixture=${fixture}`, { w: 1440, h: 900, dpr: 2 });
await settle(page, 1500);
const info = await page.evaluate(() => {
  const { store } = window.__up;
  const t = store.tree.value;
  return { nodes: t.nodes.length, frames: t.frames.length, zoom: store.viewport.value.zoom };
});

async function run(name, script) {
  await settle(page, 600);
  const res = await page.evaluate(async ({ script }) => {
    const { store, view } = window.__up;
    const host = view.host;
    const r = host.getBoundingClientRect();
    const steps = [];
    if (script === 'zoom') {
      for (let i = 0; i < 90; i++) steps.push({ dy: -12, ctrl: true, x: 0.5, y: 0.5 });
      for (let i = 0; i < 90; i++) steps.push({ dy: 12, ctrl: true, x: 0.3, y: 0.6 });
      for (let i = 0; i < 60; i++) steps.push({ dy: -20, ctrl: true, x: 0.62, y: 0.4 });
      for (let i = 0; i < 60; i++) steps.push({ dy: 20, ctrl: true, x: 0.62, y: 0.4 });
    } else if (script === 'pan') {
      for (let i = 0; i < 300; i++) steps.push({ dx: Math.cos(i / 25) * 30, dy: Math.sin(i / 40) * 24, ctrl: false, x: 0.5, y: 0.5 });
    } else if (script === 'pan-zoomed') {
      for (let i = 0; i < 300; i++) steps.push({ dx: 18, dy: Math.sin(i / 30) * 12, ctrl: false, x: 0.5, y: 0.5 });
    }
    view.stats = [];
    view.recording = true;
    const stamps = [];
    await new Promise((done) => {
      let i = 0;
      const tick = (t) => {
        stamps.push(t);
        if (i < steps.length) {
          const s = steps[i++];
          host.dispatchEvent(new WheelEvent('wheel', { deltaX: s.dx ?? 0, deltaY: s.dy ?? 0, ctrlKey: s.ctrl, clientX: r.left + r.width * s.x, clientY: r.top + r.height * s.y, bubbles: true, cancelable: true }));
          requestAnimationFrame(tick);
        } else done();
      };
      requestAnimationFrame(tick);
    });
    view.recording = false;
    const intervals = [];
    for (let i = 1; i < stamps.length; i++) intervals.push(stamps[i] - stamps[i - 1]);
    return { intervals, draws: view.stats.map((s) => s.ms), modes: view.stats.map((s) => s.mode), zoom: store.viewport.value.zoom };
  }, { script });
  const out = {
    name,
    frames: res.intervals.length,
    interval_p50: +pct(res.intervals, 50).toFixed(2),
    interval_p95: +pct(res.intervals, 95).toFixed(2),
    interval_max: +Math.max(...res.intervals).toFixed(2),
    draw_p50: +pct(res.draws, 50).toFixed(2),
    draw_p95: +pct(res.draws, 95).toFixed(2),
    draw_max: +Math.max(...res.draws).toFixed(2),
    direct_frames: res.modes.filter((m) => m === 'direct').length,
  };
  return out;
}

const results = [];
await page.evaluate(() => window.__up.store.fitAll(false));
results.push(await run('zoom around cursor from fit-all (300 wheel steps, 2% .. 400%)', 'zoom'));
await page.evaluate(() => window.__up.store.fitAll(false));
results.push(await run('pan at fit-all (300 steps)', 'pan'));
await page.evaluate(() => {
  const { store } = window.__up;
  store.setViewport({ x: 0, y: 0, zoom: 1 });
});
results.push(await run('pan at 100% (300 steps)', 'pan-zoomed'));
await settle(page, 1200);
const t0 = Date.now();
const sharp = await page.evaluate(async () => {
  const { view, store } = window.__up;
  view.frames.clear();
  view.stats = [];
  view.recording = true;
  const t = performance.now();
  store.fitAll(false);
  view.request();
  await new Promise((r) => setTimeout(r, 2500));
  view.recording = false;
  return { total: view.stats.reduce((a, s) => a + s.ms, 0), frames: view.stats.length, first: view.stats[0]?.ms ?? 0, wall: performance.now() - t };
});
void t0;
await page.screenshot({ path: join(outDir, `perf-${fixture}-fit.png`) });
const report = {
  machine: `${os.cpus()[0].model}, ${os.cpus().length} cores, ${os.platform()} ${os.release()}`,
  browser: `Chromium ${browser.version()} headless, ${process.env.UP_VSYNC ? 'vsync on' : 'frame rate limit off'}`,
  viewport: '1440x900 CSS px at devicePixelRatio 2',
  fixture: info,
  results,
  cold_fit_render: sharp,
  errors,
};
writeFileSync(join(outDir, `perf-${fixture}${process.env.UP_VSYNC ? '-vsync' : ''}.json`), JSON.stringify(report, null, 2));
console.log(JSON.stringify(report, null, 2));
await browser.close();
srv.close();
