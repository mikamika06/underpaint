import http from 'node:http';
import { spawn, execFileSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, symlinkSync, writeFileSync } from 'node:fs';
import { dirname, extname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, '..');
const require = createRequire(join(repo, 'editor', 'package.json'));
const { chromium } = require('playwright-core');

const arg = (k, d) => {
  const i = process.argv.indexOf(k);
  return i > 0 ? process.argv[i + 1] : d;
};
const product = arg('--product', 'hum');
const screenKey = arg('--screen', 'now-playing');
const prompt = arg('--prompt', 'Design the now-playing screen of Hum, a music player.');
const bin = resolve(arg('--bin', fileURLToPath(new URL('../target/release/underpaint', import.meta.url))));
const workBase = resolve(arg('--work-base'));
const frames = resolve(arg('--frames'));
const deps = resolve(arg('--react-deps'));
rmSync(frames, { recursive: true, force: true });
mkdirSync(frames, { recursive: true });

const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.ttf': 'font/ttf', '.png': 'image/png', '.jpg': 'image/jpeg', '.svg': 'image/svg+xml', '.json': 'application/json', '.woff2': 'font/woff2' };
function staticServer(map) {
  const srv = http.createServer((req, res) => {
    const p = decodeURIComponent(new URL(req.url, 'http://x').pathname);
    for (const [prefix, dir] of map) {
      if (!p.startsWith(prefix)) continue;
      let f = join(dir, p.slice(prefix.length));
      if (existsSync(f) && statSync(f).isDirectory()) f = join(f, 'index.html');
      if (existsSync(f)) {
        res.writeHead(200, { 'content-type': TYPES[extname(f)] ?? 'application/octet-stream', 'cache-control': 'no-store' });
        return res.end(readFileSync(f));
      }
    }
    res.writeHead(404);
    res.end();
  });
  return new Promise((ok) => srv.listen(0, '127.0.0.1', () => ok({ srv, port: srv.address().port })));
}

const children = [];
process.on('exit', () => {
  for (const c of children) if (c.exitCode === null) c.kill('SIGTERM');
});
function startMcp(cwd) {
  const p = spawn(bin, ['mcp'], { cwd, stdio: ['pipe', 'pipe', 'pipe'] });
  children.push(p);
  let buf = '';
  let id = 0;
  const waiting = new Map();
  p.stdout.on('data', (d) => {
    buf += d;
    let i;
    while ((i = buf.indexOf('\n')) >= 0) {
      const line = buf.slice(0, i);
      buf = buf.slice(i + 1);
      if (!line.trim()) continue;
      const m = JSON.parse(line);
      if (m.id != null && waiting.has(m.id)) {
        waiting.get(m.id)(m);
        waiting.delete(m.id);
      }
    }
  });
  return {
    proc: p,
    call: (method, params) =>
      new Promise((ok) => {
        const k = ++id;
        waiting.set(k, ok);
        p.stdin.write(JSON.stringify({ jsonrpc: '2.0', id: k, method, params }) + '\n');
      }),
    notify: (method) => p.stdin.write(JSON.stringify({ jsonrpc: '2.0', method }) + '\n'),
  };
}

function openServer(root) {
  const p = spawn(bin, ['open', root, '--serve', '--port', '0'], { stdio: ['ignore', 'pipe', 'pipe'] });
  children.push(p);
  return new Promise((ok, fail) => {
    let buf = '';
    p.stdout.on('data', (d) => {
      buf += d;
      const m = buf.match(/http:\/\/127\.0\.0\.1:\d+/);
      if (m) ok({ proc: p, url: m[0] + '/' });
    });
    p.on('exit', (c) => fail(new Error(`server exited ${c}`)));
  });
}

const stageSrv = await staticServer([['/fonts/', join(repo, 'editor', 'dist', 'fonts')], ['/', here]]);
const browser = await chromium.launch({ headless: true, args: ['--disable-gpu-vsync', '--font-render-hinting=none'] });
const ctx = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 });
const page = await ctx.newPage();
await page.goto(`http://127.0.0.1:${stageSrv.port}/stage.html`);
await page.evaluate(() => document.fonts.ready);

const shots = [];
let n = 0;
async function snap(phase, dur) {
  const file = join(frames, `${String(n++).padStart(5, '0')}.jpg`);
  await page.screenshot({ path: file, type: 'jpeg', quality: 90 });
  shots.push({ file, phase, t: Date.now(), dur });
}
const st = (fn, ...a) => page.evaluate(([fn, a]) => window.stage[fn](...a), [fn, a]);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const replay = arg('--replay') ? resolve(arg('--replay')) : null;
const work = join(workBase, product, 'work');
let server = null;
let editorFrame = null;
async function bootEditor(url, withDoc = true) {
  await st('editor', url);
  await sleep(100);
  editorFrame = page.frames().find((f) => f.url().startsWith(url.split('?')[0]));
  await editorFrame.waitForFunction((withDoc) => window.__upBoot && window.__up && (!withDoc || window.__up.store.tree.value), withDoc, { timeout: 30000 });
  if (withDoc) await editorFrame.evaluate(() => window.__up.store.fitAll(false));
}
if (replay || arg('--dry')) {
  rmSync(join(workBase, product), { recursive: true, force: true });
  mkdirSync(work, { recursive: true });
  server = await openServer(work);
  await bootEditor(server.url, false);
  await sleep(400);
}

await st('caption', '1', 'Ask <b>Claude Code</b> for a screen');
await st('sub', '');
await st('foot', 'claude -p, only the Underpaint MCP tools', replay ? 'replayed from its transcript at its own timing' : '');
for (let i = 0; i <= prompt.length; i += 2) {
  await st('type', prompt.slice(0, i));
  await snap('type', 55);
}
await st('type', prompt);
await snap('type', 350);

const S = (x) => x.replace(/^mcp__underpaint__/, '');
function describe(t) {
  const i = t.input ?? {};
  const name = S(t.name);
  if (name === 'write') return `write <span class="k">${i.path ?? ''}</span>`;
  if (name === 'patch') {
    let ops = i.ops;
    if (typeof ops === 'string') try { ops = JSON.parse(ops); } catch { ops = []; }
    const k = Array.isArray(ops) ? ops.length : 1;
    return `patch <span class="k">${k} edit${k === 1 ? '' : 's'}</span>`;
  }
  if (name === 'render') return `render <span class="k">${i.screen ?? i.page ?? i.path ?? ''}</span>`;
  if (name === 'icons' || name === 'images') return `${name} <span class="k">${(i.query ?? '').slice(0, 24)}</span>`;
  if (name === 'guide') return `guide <span class="k">${i.topic ?? ''}</span>`;
  return name;
}
const esc = (s) => s.replace(/[&<>]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;' })[c]);

await st('caption', '2', 'It builds the screen <b>live</b> in the editor');
const outDir = replay ?? join(here, product, screenKey, 'session');
if (existsSync(outDir) && !arg('--dry') && !replay) {
  const keep = join(here, product, screenKey, `attempt-${new Date().toISOString().replace(/[:.]/g, '-')}`);
  execFileSync('mv', [outDir, keep]);
}
const dry = arg('--dry');
let harnessDone = false;
let harnessOut = '';
let events = [];
let mcp = null;
if (replay) {
  const ev = readFileSync(join(replay, 'transcript.jsonl'), 'utf8').split('\n').filter((l) => l.trim()).map((l) => JSON.parse(l));
  const tm = readFileSync(join(replay, 'timing.tsv'), 'utf8').split('\n').filter((l) => l.trim()).map((l) => Number(l.split('\t')[1]));
  if (ev.length !== tm.length) throw new Error(`transcript has ${ev.length} events, timing ${tm.length}`);
  events = ev.map((e, i) => ({ e, at: tm[i] * 1000 }));
  mcp = startMcp(work);
  await mcp.call('initialize', { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'hero-replay', version: '1' } });
  mcp.notify('notifications/initialized');
} else if (dry) {
  setTimeout(() => execFileSync('cp', [dry, work]), 1500);
  setTimeout(() => (harnessDone = true), 4000);
} else {
  const harness = spawn('python3', [join(repo, 'tools', 'agent_session.py'), '--product', product, '--screen', screenKey, '--bin', bin, '--gallery', here, '--work-base', workBase, '--prompt', prompt], { stdio: ['ignore', 'pipe', 'pipe'] });
  children.push(harness);
  harness.stdout.on('data', (d) => (harnessOut += d));
  harness.on('exit', () => (harnessDone = true));
}
const t0 = Date.now();
while (!existsSync(work) && Date.now() - t0 < 30000) await sleep(100);
if (!server) {
  await sleep(300);
  server = await openServer(work);
}
let docName = null;
let pos = 0;
let lastFit = 0;
const transcript = join(outDir, 'transcript.jsonl');
const replayLog = [];

function newLines() {
  if (replay) {
    const now = Date.now() - t0;
    const due = [];
    while (pos < events.length && events[pos].at <= now) due.push(events[pos++].e);
    if (pos >= events.length) harnessDone = true;
    return due;
  }
  if (!existsSync(transcript)) return [];
  const buf = readFileSync(transcript, 'utf8');
  const lines = buf.slice(pos).split('\n');
  const tail = lines.pop();
  pos = buf.length - tail.length;
  const out = [];
  for (const l of lines) {
    if (!l.trim()) continue;
    try { out.push(JSON.parse(l)); } catch {}
  }
  return out;
}

async function pump() {
  for (const e of newLines()) {
    if (replay && e.type === 'assistant') {
      for (const b of e.message?.content ?? []) {
        const name = b.type === 'tool_use' ? S(b.name) : '';
        if (name === 'write' || name === 'patch') {
          const r = await mcp.call('tools/call', { name, arguments: b.input });
          replayLog.push({ at: Date.now() - t0, tool: name, error: !!r.result?.isError, text: (r.result?.content ?? []).map((c) => c.text ?? '').join(' ').slice(0, 160) });
        }
      }
    }
    if (e.type === 'assistant') {
      for (const b of e.message?.content ?? []) {
        if (b.type === 'tool_use') await st('line', `⏺ ${describe(b)}`);
        else if (b.type === 'text' && b.text.trim()) {
          const s = b.text.trim().split(/(?<=[.!?:])\s/)[0].slice(0, 120);
          await st('line', esc(s), 'say');
        }
      }
    } else if (e.type === 'result') {
      await st('line', `✓ done · ${e.num_turns} turns · ${Math.round((e.duration_ms ?? 0) / 1000)} s`, 'done');
    }
  }
}

while (!harnessDone) {
  if (!docName) {
    const up = existsSync(work) ? readdirSync(work).find((f) => f.endsWith('.up')) : null;
    if (up) {
      docName = up;
      await bootEditor(`${server.url}?file=${encodeURIComponent(up)}`);
    }
  }
  await pump();
  if (editorFrame && Date.now() - lastFit > 1500) {
    await editorFrame.evaluate(() => window.__up.store.fitAll(false)).catch(() => {});
    lastFit = Date.now();
  }
  await st('sub', `· ${Math.round((Date.now() - t0) / 1000)} s`);
  await snap('build');
  await sleep(250);
}
await pump();
await st('sub', '');
await snap('build');
const sessionMs = Date.now() - t0;
if (mcp) mcp.proc.kill('SIGTERM');

if (server.proc.exitCode !== null || server.proc.signalCode) server = await openServer(work);
else {
  try {
    await fetch(server.url + 'api/info');
  } catch {
    server = await openServer(work);
  }
}
docName = docName ?? readdirSync(work).find((f) => f.endsWith('.up'));
await bootEditor(`${server.url}?file=${encodeURIComponent(docName)}`);
await sleep(600);

const pick = await editorFrame.evaluate(() => {
  const { store } = window.__up;
  const nodes = store.tree.value.nodes.filter((x) => !x.sub);
  const kids = (id) => nodes.filter((x) => x.parent === id);
  let best = null;
  for (const n of nodes) {
    if (!['row', 'frame'].includes(n.kind) || /status|tab/i.test(n.path)) continue;
    const k = kids(n.id);
    if (k.length < 2 || k.length > 6) continue;
    if (k.some((c) => c.w < 32 || c.h < 32)) continue;
    const cy = k.map((c) => c.m[5] + c.h / 2);
    if (Math.max(...cy) - Math.min(...cy) > 4 || k[1].m[4] <= k[0].m[4]) continue;
    const score = k.length * 10000 + Math.min(...k.map((c) => c.w * c.h));
    const big = k.reduce((m, c, i) => (c.w * c.h > k[m].w * k[m].h ? i : m), 0);
    const nb = big < k.length - 1 ? big + 1 : big - 1;
    if (!best || score > best.score) best = { score, a: k[big].path, b: k[nb].path, fx: nb > big ? 0.85 : 0.15 };
  }
  return best;
});
if (!pick) throw new Error('no row to reorder');
const inner = (path) =>
  editorFrame.evaluate((path) => {
    const { store, view } = window.__up;
    const n = store.tree.value.nodes.find((x) => x.path === path && !x.sub);
    const r = view.host.getBoundingClientRect();
    const a = store.toScreen({ x: n.m[4], y: n.m[5] });
    const z = store.viewport.value.zoom;
    return { x: r.left + a.x, y: r.top + a.y, w: n.w * z, h: n.h * z };
  }, path);
const box = await st('editorBox');
const toPage = (b, fx = 0.5, fy = 0.5) => [box.x + (b.x + b.w * fx) * box.s, box.y + (b.y + b.h * fy) * box.s];
const sel = () => editorFrame.evaluate(() => window.__up.store.selectedNodes.value.map((x) => x.path));

await st('caption', '3', '<b>Drag</b> to change it by hand');
await st('foot', 'the editor saves to the same file the agent wrote', '');
const A = toPage(await inner(pick.a));
let cur = [box.x + 812 * 0.8, box.y + 592 * 0.85];
async function glide(to, steps, phase, dur, down = false) {
  const from = cur;
  for (let i = 1; i <= steps; i++) {
    const p = [from[0] + ((to[0] - from[0]) * i) / steps, from[1] + ((to[1] - from[1]) * i) / steps];
    await page.mouse.move(p[0], p[1]);
    await st('cursor', p[0], p[1], down);
    await snap(phase, dur);
  }
  cur = to;
}
await st('cursor', cur[0], cur[1], false);
await snap('drag', 120);
await glide(A, 8, 'drag', 45);
await page.mouse.click(A[0], A[1]);
await sleep(150);
for (let i = 0; i < 6 && (await sel())[0] !== pick.a; i++) {
  await page.mouse.dblclick(A[0], A[1]);
  await sleep(150);
}
await snap('drag', 200);
const before = readFileSync(join(work, docName), 'utf8');
const Bb = await inner(pick.b);
const horiz = true;
const target = toPage(Bb, horiz ? pick.fx : 0.5, horiz ? 0.5 : pick.fx);
await page.mouse.down();
await st('cursor', A[0], A[1], true);
await snap('drag', 90);
await glide(target, 14, 'drag', 55, true);
await sleep(120);
await snap('drag', 150);
await page.mouse.up();
await st('cursor', target[0], target[1], false);
let after = before;
for (let i = 0; i < 50 && after === before; i++) {
  await sleep(100);
  after = readFileSync(join(work, docName), 'utf8');
}
await sleep(300);
await snap('drag', 500);

await st('caption', '4', '<b>Export</b> to React and run it');
await st('foot', '', '');
const canReact = await editorFrame.evaluate(() => {
  const s = window.__up.store;
  const id = s.tree.value.frames[0];
  try {
    const r = s.exportCode(id, 'react');
    return !!r && r.files.length > 0;
  } catch {
    return false;
  }
});
let proj = null;
let exportedVia = 'editor';
if (canReact) {
  const exportBtn = editorFrame.locator('button', { hasText: /^\s*Export\s*$/ }).first();
  const eb = await exportBtn.boundingBox();
  await glide([eb.x + eb.width / 2, eb.y + eb.height / 2], 8, 'export', 45);
  await page.mouse.click(cur[0], cur[1]);
  await sleep(400);
  await snap('export', 250);
  const reactOpt = editorFrame.locator('[data-format="react"]').first();
  if (await reactOpt.isDisabled()) throw new Error('React export is disabled in the editor dialog');
  const rb = await reactOpt.boundingBox();
  await glide([rb.x + rb.width / 2, rb.y + rb.height / 2], 6, 'export', 45);
  await page.mouse.click(cur[0], cur[1]);
  await sleep(300);
  await snap('export', 250);
  const go = editorFrame.locator('[data-export-go]').first();
  const gb = await go.boundingBox();
  await glide([gb.x + gb.width / 2, gb.y + gb.height / 2], 6, 'export', 45);
  await page.mouse.click(cur[0], cur[1]);
  for (let i = 0; i < 60 && !proj; i++) {
    await sleep(150);
    const ex = join(work, 'export');
    if (existsSync(ex)) {
      const stack = [ex];
      while (stack.length && !proj) {
        const d = stack.pop();
        for (const f of readdirSync(d)) {
          const p = join(d, f);
          if (f === 'package.json') proj = d;
          else if (statSync(p).isDirectory() && f !== 'node_modules') stack.push(p);
        }
      }
    }
  }
  await sleep(300);
  await snap('export', 700);
} else {
  exportedVia = 'cli';
  await st('cursor', null);
  await st('final', false);
  const app = join(work, 'app');
  const cmd = `underpaint export ${docName} --to react -o app`;
  for (let i = 0; i <= cmd.length; i += 3) {
    await st('cmd', cmd.slice(0, i));
    await snap('export', 40);
  }
  await st('cmd', cmd);
  const outText = execFileSync(bin, ['export', join(work, docName), '--to', 'react', '-o', app], { encoding: 'utf8' });
  const nfiles = outText.trim().split('\n').filter(Boolean).length;
  await st('line', `wrote <span class="k">${nfiles} files</span>: src/screens, src/components, public`, 'done');
  await snap('export', 600);
  proj = app;
}
if (!proj) throw new Error('the editor export wrote no React project');
const t1 = Date.now();
if (!existsSync(join(proj, 'node_modules'))) symlinkSync(join(deps, 'node_modules'), join(proj, 'node_modules'), 'dir');
execFileSync(join(proj, 'node_modules', '.bin', 'vite'), ['build', '--logLevel', 'error'], { cwd: proj, stdio: ['ignore', 'pipe', 'pipe'] });
const buildMs = Date.now() - t1;
const appSrv = await staticServer([['/', join(proj, 'dist')]]);
await st('cursor', null);
await st('app', `http://127.0.0.1:${appSrv.port}/`, `localhost:${appSrv.port}`);
await page.waitForTimeout(800);
await st('final', true);
await st('foot', 'left: the editor · right: the exported React app, built with Vite', '');
await snap('final', 1900);
await st('caption', '', 'One sentence → a <b>designed screen</b> → <b>running React</b>');
await snap('open', 1500);

writeFileSync(join(frames, 'frames.json'), JSON.stringify({ shots, sessionMs, buildMs, exportedVia, pick, docName, project: proj, replay: replay ? { from: replay, calls: replayLog } : null, edit: { before: before.length, after: after.length, changed: before !== after }, harness: harnessOut.slice(0, 2000) }, null, 1));
await browser.close();
server.proc.kill('SIGTERM');
stageSrv.srv.close();
appSrv.srv.close();
console.log(JSON.stringify({ frames: shots.length, sessionMs, buildMs, exportedVia, pick, changed: before !== after, replay: replayLog }));
