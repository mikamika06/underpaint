import { readFileSync, mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { serve, launch, settle, here } from './lib.mjs';

const outDir = process.argv[2] ?? join(here, 'out', 'live');
mkdirSync(outDir, { recursive: true });
const path = 'app.up';
let text = readFileSync(join(here, '..', '..', 'demo', 'login.up'), 'utf8');
const clients = new Set();
const puts = [];

function push(by) {
  const msg = `event: changed\ndata: ${JSON.stringify({ type: 'changed', path, text, by })}\n\n`;
  for (const c of clients) c.write(msg);
}

async function api(req, res, url) {
  if (url.pathname === '/api/files') {
    res.writeHead(200, { 'content-type': 'application/json' });
    return res.end(JSON.stringify({ files: [{ path }] }));
  }
  if (url.pathname === '/api/file' && req.method === 'GET') {
    res.writeHead(200, { 'content-type': 'text/plain; charset=utf-8' });
    return res.end(text);
  }
  if (url.pathname === '/api/file' && req.method === 'PUT') {
    let body = '';
    for await (const ch of req) body += ch;
    text = body;
    puts.push({ t: Date.now(), body });
    res.writeHead(200);
    res.end('ok');
    return push('editor');
  }
  if (url.pathname === '/api/events') {
    res.writeHead(200, { 'content-type': 'text/event-stream', 'cache-control': 'no-store', connection: 'keep-alive' });
    res.write(': hello\n\n');
    clients.add(res);
    req.on('close', () => clients.delete(res));
    return;
  }
  res.writeHead(404);
  res.end();
}

const welcome = `
screen Welcome w=390 h=844 fill=$bg
  col page w=fill h=fill pad=24 gap=24 justify=end
    col hero gap=12
      text title "Your workspace is ready" style=$h1 color=$ink
      text sub "Invite your team or start a first project. Everything syncs as you work." style=$body color=$muted w=fill
    col steps gap=12 w=fill
      row s1 w=fill h=56 px=16 gap=12 align=center radius=12 fill=#F1F5F9
        icon "users" size=20 color=$primary
        text "Invite teammates" style=$body color=$ink
      row s2 w=fill h=56 px=16 gap=12 align=center radius=12 fill=#F1F5F9
        icon "folder" size=20 color=$primary
        text "Create a project" style=$body color=$ink
      row s3 w=fill h=56 px=16 gap=12 align=center radius=12 fill=#F1F5F9
        icon "settings" size=20 color=$primary
        text "Set up integrations" style=$body color=$ink
    row cta w=fill h=52 radius=12 fill=$primary justify=center align=center role=button
      text "Get started" size=17 weight=600 color=#FFFFFF
`;

const { srv, url } = await serve(undefined, 0, api);
const browser = await launch();
const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 2 });
const page = await ctx.newPage();
const errors = [];
page.on('pageerror', (e) => errors.push(String(e)));
page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
await page.goto(url);
await page.waitForFunction(() => window.__upBoot && window.__up?.store.tree.value && window.__up.store.live.value.connected);
await page.evaluate(() => window.__up.store.fitAll(false));
await settle(page, 600);

let failed = 0;
const check = (cond, msg) => {
  console.log(`${cond ? 'ok  ' : 'FAIL'} ${msg}`);
  if (!cond) failed++;
};

const mode = await page.evaluate(() => window.__up.store.live.value.mode);
check(mode === 'served', `served mode detected (${mode})`);

const titleId = await page.evaluate(() => {
  const n = window.__up.store.tree.value.nodes.find((x) => x.name === 'title');
  window.__up.store.select([{ id: n.id }]);
  return n.id;
});

text = text.replace(/\n$/, '') + '\n' + welcome;
const t0 = Date.now();
push('agent');
const shots = [];
for (const ms of [60, 160, 260, 420, 900]) {
  const wait = t0 + ms - Date.now();
  if (wait > 0) await page.waitForTimeout(wait);
  const file = join(outDir, `arrive-${String(ms).padStart(4, '0')}ms.png`);
  await page.screenshot({ path: file });
  shots.push(file);
}
await settle(page, 400);
const after = await page.evaluate(() => {
  const { store } = window.__up;
  return {
    frames: store.tree.value.frames.length,
    names: store.childrenOf(null).map((n) => n.name),
    sel: store.selection.value,
    badge: document.querySelector('.up-live')?.textContent ?? null,
    hasWelcome: store.text().includes('screen Welcome'),
  };
});
check(after.hasWelcome && after.names.includes('Welcome'), `agent's new screen arrived (${after.names.join(', ')})`);
check(after.sel.length === 1 && after.sel[0].id === titleId, 'selection kept across the external change');
check(!!after.badge && /agent/i.test(after.badge), `agent indicator shown (${after.badge})`);

text = text.replace('"Welcome back"', '"Good to see you"');
push('agent');
await settle(page, 300);
const t2 = await page.evaluate(() => window.__up.store.text());
check(t2.includes('"Good to see you"'), 'text change from the agent applied');
const sel2 = await page.evaluate(() => window.__up.store.selection.value);
check(sel2.length === 1 && sel2[0].id === titleId, 'selection kept on the edited node (stable id)');
await page.screenshot({ path: join(outDir, 'edited.png') });

const putsBefore = puts.length;
await page.evaluate(() => {
  const { store } = window.__up;
  const n = store.tree.value.nodes.find((x) => x.name === 'help');
  store.apply([{ op: 'text', id: n.id, text: 'Need help?' }]);
});
const tEdit = Date.now();
await page.waitForFunction(() => !window.__up.store.dirty.value, null, { timeout: 3000 }).catch(() => {});
await page.waitForTimeout(100);
const put = puts[putsBefore];
check(!!put && put.body.includes('"Need help?"'), `editor edit saved with PUT /api/file${put ? ` after ${put.t - tEdit} ms` : ''}`);
check(puts.length - putsBefore === 1, `one PUT for one edit (${puts.length - putsBefore})`);
const echo = await page.evaluate(() => window.__up.store.text().includes('"Need help?"'));
check(echo, 'echo of our own save does not undo the edit');

await page.waitForTimeout(2800);
const idle = await page.evaluate(() => window.__up.store.live.value.agentEditing);
check(!idle, 'agent indicator goes away when the agent is idle');

console.log(`screenshots:\n${shots.join('\n')}`);
if (errors.length) console.log('page errors:', errors);
for (const c of clients) c.end();
await browser.close();
srv.close();
process.exit(failed ? 1 : 0);
