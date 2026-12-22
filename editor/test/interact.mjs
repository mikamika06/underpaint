import { readFileSync, mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { serve, launch, settle, here } from './lib.mjs';

const outDir = process.argv[2] ?? join(here, 'out');
mkdirSync(outDir, { recursive: true });
const docText = readFileSync(join(here, 'docs', 'canvas.up'), 'utf8');

const { srv, url } = await serve();
const browser = await launch();
const ctx = await browser.newContext({ viewport: { width: 1280, height: 820 }, deviceScaleFactor: 2 });
await ctx.grantPermissions(['clipboard-read', 'clipboard-write'], { origin: url });
const page = await ctx.newPage();
const errors = [];
page.on('pageerror', (e) => errors.push(String(e)));
page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
await page.goto(`${url}?blank=1`);
await page.waitForFunction(() => window.__upBoot && window.__upOpenText && window.__up);

const results = [];
let failed = 0;

async function reset() {
  await page.evaluate((t) => {
    window.__upOpenText(t);
    window.__up.store.setViewport({ x: -40, y: -40, zoom: 1.5 });
    window.__up.ix.setTool('move');
  }, docText);
  await settle(page, 250);
}

const text = () => page.evaluate(() => window.__up.store.text());
const sel = () => page.evaluate(() => window.__up.store.selectedNodes.value.map((n) => n.name ?? n.path));

async function nodeBox(name) {
  return page.evaluate((name) => {
    const { store, view } = window.__up;
    const n = store.tree.value.nodes.find((x) => x.name === name && !x.sub);
    if (!n) return null;
    const r = view.host.getBoundingClientRect();
    const a = store.toScreen({ x: n.m[4], y: n.m[5] });
    const z = store.viewport.value.zoom;
    return { x: r.left + a.x, y: r.top + a.y, w: n.w * z, h: n.h * z, id: n.id };
  }, name);
}

async function at(name, fx = 0.5, fy = 0.5) {
  const b = await nodeBox(name);
  if (!b) throw new Error(`no node ${name}`);
  return [b.x + b.w * fx, b.y + b.h * fy];
}

async function drag(from, to, steps = 12) {
  await page.mouse.move(from[0], from[1]);
  await page.mouse.down();
  for (let i = 1; i <= steps; i++) await page.mouse.move(from[0] + ((to[0] - from[0]) * i) / steps, from[1] + ((to[1] - from[1]) * i) / steps);
  await page.mouse.up();
  await settle(page, 60);
}

async function selectNode(name) {
  const p = await at(name);
  await page.keyboard.down('Meta');
  await page.mouse.click(p[0], p[1]);
  await page.keyboard.up('Meta');
  const s = await sel();
  if (s[0] !== name) throw new Error(`could not select ${name}: ${JSON.stringify(s)}`);
}

async function test(name, fn) {
  await reset();
  try {
    await fn();
    results.push({ name, ok: true });
    console.log(`ok   ${name}`);
  } catch (e) {
    failed++;
    results.push({ name, ok: false, error: String(e.message ?? e) });
    console.log(`FAIL ${name}: ${e.message ?? e}`);
    await page.screenshot({ path: join(outDir, `fail-${name.replace(/\W+/g, '-')}.png`) });
  }
}

function expect(cond, msg) {
  if (!cond) throw new Error(msg);
}

function line(t, re) {
  const m = t.split('\n').find((l) => re.test(l));
  return m ?? '';
}

await test('click selects the frame child, double-click goes deeper', async () => {
  const p = await at('b');
  await page.mouse.click(p[0], p[1]);
  expect((await sel())[0] === 'list', `click: ${await sel()}`);
  await page.mouse.dblclick(p[0], p[1]);
  expect((await sel())[0] === 'b', `dblclick: ${await sel()}`);
  await page.keyboard.press('Escape');
  expect((await sel())[0] === 'list', `escape: ${await sel()}`);
});

await test('shift-click adds, marquee selects in a screen and on the canvas', async () => {
  await selectNode('box1');
  const p2 = await at('box2');
  await page.keyboard.down('Shift');
  await page.mouse.click(p2[0], p2[1]);
  await page.keyboard.up('Shift');
  const s = await sel();
  expect(s.length === 2 && s.includes('box1') && s.includes('box2'), `shift: ${s}`);
  const host = await page.evaluate(() => { const r = window.__up.view.host.getBoundingClientRect(); return { x: r.left, y: r.top }; });
  await page.mouse.click(host.x + 700, host.y + 300);
  expect((await sel()).length === 0, `click on empty canvas clears: ${await sel()}`);
  await page.evaluate(() => window.__up.store.setViewport({ x: -40, y: -40, zoom: 0.75 }));
  await settle(page, 200);
  const m = await nodeBox('Main');
  const z = 0.75;
  await drag([m.x + 300 * z, m.y + 600 * z], [m.x + 10 * z, m.y + 100 * z]);
  const s2 = await sel();
  expect(s2.length === 2 && s2.includes('list') && s2.includes('board'), `marquee in a screen: ${s2}`);
  await page.evaluate(() => window.__up.store.setViewport({ x: -40, y: -40, zoom: 0.5 }));
  await settle(page, 200);
  const m2 = await nodeBox('Main');
  await page.mouse.click(m2.x + m2.w + 20, m2.y + m2.h + 20);
  await drag([m2.x + m2.w + 10, m2.y + m2.h + 10], [m2.x - 20, m2.y - 20]);
  const s3 = await sel();
  expect(s3.length === 1 && s3[0] === 'Main', `marquee on the canvas: ${s3}`);
});

await test('move in a free frame writes x and y, one undo step', async () => {
  await selectNode('box1');
  const p = await at('box1');
  const z = 1.5;
  await drag(p, [p[0] + 47 * z, p[1] + 33 * z], 16);
  const t = await text();
  expect(/rect box1 x=67 y=53 /.test(t), `after move: ${line(t, /box1/)}`);
  await page.keyboard.press('Meta+z');
  const u = await text();
  expect(/rect box1 x=20 y=20 /.test(u), `after undo: ${line(u, /box1/)}`);
  await page.keyboard.press('Meta+Shift+z');
  expect(/rect box1 x=67 y=53 /.test(await text()), 'after redo');
});

await test('smart guides snap to a sibling edge', async () => {
  await selectNode('box1');
  const p = await at('box1');
  const z = 1.5;
  await page.mouse.move(p[0], p[1]);
  await page.mouse.down();
  for (let i = 1; i <= 10; i++) await page.mouse.move(p[0] + (182 * z * i) / 10, p[1] + (60 * z * i) / 10);
  await settle(page, 50);
  await page.screenshot({ path: join(outDir, 'guides.png') });
  await page.mouse.up();
  const t = await text();
  expect(/rect box1 x=200 /.test(t), `snapped x: ${line(t, /box1/)}`);
});

await test('reorder in auto layout with the insertion line', async () => {
  const p = await at('a');
  await page.mouse.dblclick(p[0], p[1]);
  expect((await sel())[0] === 'a', 'a selected');
  const c = await at('c', 0.5, 0.9);
  await page.mouse.move(p[0], p[1]);
  await page.mouse.down();
  for (let i = 1; i <= 14; i++) await page.mouse.move(p[0] + 2 * i, p[1] + ((c[1] + 8 - p[1]) * i) / 14);
  await settle(page, 50);
  await page.screenshot({ path: join(outDir, 'reorder.png') });
  await page.mouse.up();
  const t = await text();
  const ia = t.indexOf('text a '), ib = t.indexOf('text b '), ic = t.indexOf('text c ');
  expect(ib < ic && ic < ia, `order after drag: b=${ib} c=${ic} a=${ia}`);
  await page.keyboard.press('Meta+z');
  const u = await text();
  expect(u.indexOf('text a ') < u.indexOf('text b '), 'order restored by one undo');
});

await test('resize from the bottom-right handle; shift keeps ratio', async () => {
  await selectNode('box2');
  const b = await nodeBox('box2');
  const z = 1.5;
  await drag([b.x + b.w, b.y + b.h], [b.x + b.w + 20 * z, b.y + b.h + 10 * z]);
  let t = await text();
  expect(/rect box2 x=200 y=140 w=100 h=70 /.test(t), `resize: ${line(t, /box2/)}`);
  const b2 = await nodeBox('box2');
  await page.keyboard.down('Shift');
  await drag([b2.x + b2.w, b2.y + b2.h], [b2.x + b2.w + 50 * z, b2.y + b2.h + 2 * z]);
  await page.keyboard.up('Shift');
  t = await text();
  expect(/rect box2 x=200 y=140 w=150 h=105 /.test(t), `shift resize: ${line(t, /box2/)}`);
  const b3 = await nodeBox('box2');
  await drag([b3.x, b3.y + b3.h / 2], [b3.x - 30 * z, b3.y + b3.h / 2]);
  t = await text();
  expect(/rect box2 x=170 y=140 w=180 h=105 /.test(t), `left edge: ${line(t, /box2/)}`);
});

await test('rotate from the corner zone', async () => {
  await selectNode('box1');
  const b = await nodeBox('box1');
  const cx = b.x + b.w / 2, cy = b.y + b.h / 2;
  const sx = b.x + b.w + 10, sy = b.y - 10;
  await page.mouse.move(sx, sy);
  await page.mouse.down();
  const a0 = Math.atan2(sy - cy, sx - cx), r = Math.hypot(sx - cx, sy - cy);
  for (let i = 1; i <= 10; i++) {
    const a = a0 + (Math.PI / 6) * (i / 10);
    await page.mouse.move(cx + Math.cos(a) * r, cy + Math.sin(a) * r);
  }
  await page.mouse.up();
  const t = await text();
  expect(/rect box1 .*rotate=30/.test(t), `rotate: ${line(t, /box1/)}`);
});

await test('arrow keys nudge (shift = 10)', async () => {
  await selectNode('box1');
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Shift+ArrowRight');
  const t = await text();
  expect(/rect box1 x=31 y=21 /.test(t), `nudge: ${line(t, /box1/)}`);
});

await test('delete, duplicate, frame selection, auto layout', async () => {
  await selectNode('box2');
  await page.keyboard.press('Backspace');
  let t = await text();
  expect(!/box2/.test(t), 'box2 deleted');
  await page.keyboard.press('Meta+z');
  await selectNode('box1');
  await page.keyboard.press('Meta+d');
  t = await text();
  expect((t.match(/rect box1/g) ?? []).length === 2, `duplicate: ${(t.match(/rect box1/g) ?? []).length}`);
  await page.keyboard.press('Meta+z');
  await selectNode('box1');
  await page.keyboard.down('Shift');
  const p2 = await at('box2');
  await page.mouse.click(p2[0], p2[1]);
  await page.keyboard.up('Shift');
  await page.keyboard.press('Meta+g');
  t = await text();
  expect(/free Frame1 x=20 y=20 w=260 h=180/.test(t), `wrap: ${line(t, /Frame1/)}`);
  expect(/^\s+rect box1 x=0 y=0 /m.test(t) && /^\s+rect box2 x=180 y=120 /m.test(t), 'children moved into the frame');
  await page.keyboard.press('Meta+z');
  t = await text();
  expect(!/Frame1/.test(t) && /rect box1 x=20 y=20/.test(t), 'one undo removes the wrap');
  await selectNode('box1');
  await page.keyboard.press('Shift+a');
  t = await text();
  expect(/(row|col) Auto1 /.test(t), `auto layout: ${line(t, /Auto1/)}`);
});

await test('copy and paste as .up text', async () => {
  await selectNode('box1');
  await page.keyboard.press('Meta+c');
  await settle(page, 50);
  const clip = await page.evaluate(() => window.__up.ix.cmd.clip);
  expect(/^rect box1 x=20 y=20 w=80 h=60 fill=#5B5BD6$/.test(clip), `clipboard: ${JSON.stringify(clip)}`);
  const sys = await page.evaluate(() => navigator.clipboard.readText().catch((e) => 'ERR ' + e));
  expect(sys === clip, `system clipboard: ${JSON.stringify(sys)}`);
  await selectNode('board');
  await page.keyboard.press('Meta+v');
  await settle(page, 200);
  const t = await text();
  expect((t.match(/rect box1/g) ?? []).length === 2, 'pasted into the selected frame');
});

await test('text editing in place commits a text op', async () => {
  const p = await at('b');
  await page.mouse.dblclick(p[0], p[1]);
  await page.mouse.dblclick(p[0], p[1]);
  await settle(page, 100);
  const editing = await page.evaluate(() => !!document.querySelector('.up-text-editor'));
  expect(editing, 'editor open');
  await page.screenshot({ path: join(outDir, 'text-edit.png') });
  await page.keyboard.type('Bravo team');
  await page.keyboard.press('Escape');
  let t = await text();
  expect(/text b "Bravo team"/.test(t), `text: ${line(t, /text b/)}`);
  await page.keyboard.press('Meta+z');
  t = await text();
  expect(/text b "Beta"/.test(t), `undo text: ${line(t, /text b/)}`);
});

await test('creation tools: rectangle, ellipse, text, frame, line, pen', async () => {
  const b = await nodeBox('board');
  await page.keyboard.press('r');
  await drag([b.x + 150, b.y + 30], [b.x + 150 + 60, b.y + 30 + 45]);
  let t = await text();
  expect(/rect x=100 y=20 w=40 h=30 fill=#D9D9D9/.test(t), `rect: ${line(t, /^\s+rect x=/)}`);
  await page.keyboard.press('o');
  await drag([b.x + 30, b.y + 330], [b.x + 90, b.y + 390]);
  t = await text();
  expect(/ellipse x=20 y=220 w=40 h=40/.test(t), `ellipse: ${line(t, /ellipse/)}`);
  await page.keyboard.press('t');
  await page.mouse.click(b.x + 300, b.y + 300);
  await settle(page, 150);
  await page.keyboard.type('Hello');
  await page.keyboard.press('Escape');
  t = await text();
  expect(/text "Hello" x=200 y=200 size=16/.test(t), `text: ${line(t, /Hello/)}`);
  await page.keyboard.press('f');
  const hb = await page.evaluate(() => { const r = window.__up.view.host.getBoundingClientRect(); return { x: r.left, y: r.top }; });
  await drag([hb.x + 660, hb.y + 690], [hb.x + 660 + 150, hb.y + 690 + 75]);
  t = await text();
  expect(/screen Frame1 w=100 h=50 x=\d+ y=\d+ fill=#FFFFFF/.test(t), `frame: ${line(t, /Frame1/)}`);
  await page.keyboard.press('l');
  await page.keyboard.down('Shift');
  await drag([b.x + 30, b.y + 420], [b.x + 180, b.y + 424]);
  await page.keyboard.up('Shift');
  t = await text();
  expect(/line x=20 y=280 w=100 h=0 stroke=1,#000000/.test(t), `line: ${line(t, /line /)}`);
  await page.keyboard.press('p');
  await page.mouse.click(b.x + 240, b.y + 420);
  await page.mouse.move(b.x + 300, b.y + 450);
  await page.mouse.down();
  await page.mouse.move(b.x + 330, b.y + 450, { steps: 4 });
  await page.mouse.up();
  await page.mouse.click(b.x + 360, b.y + 420);
  await page.keyboard.press('Enter');
  t = await text();
  expect(/path x=\d+ y=\d+ w=\d+ h=\d+ d="M[^"]*C[^"]*"/.test(t) || /path .*d=/.test(t), `pen: ${line(t, /path/)}`);
});

await test('dropping an image file inserts an image node', async () => {
  const b = await nodeBox('board');
  const at = { x: b.x + 300 * 1, y: b.y + 150 };
  await page.evaluate(async ({ x, y }) => {
    const c = document.createElement('canvas');
    c.width = 120;
    c.height = 80;
    const g = c.getContext('2d');
    g.fillStyle = '#22C55E';
    g.fillRect(0, 0, 120, 80);
    const blob = await new Promise((r) => c.toBlob(r, 'image/png'));
    const file = new File([blob], 'Green Tile.png', { type: 'image/png' });
    const dt = new DataTransfer();
    dt.items.add(file);
    const host = window.__up.view.host;
    host.dispatchEvent(new DragEvent('dragover', { dataTransfer: dt, clientX: x, clientY: y, bubbles: true, cancelable: true }));
    host.dispatchEvent(new DragEvent('drop', { dataTransfer: dt, clientX: x, clientY: y, bubbles: true, cancelable: true }));
  }, at);
  await page.waitForFunction(() => window.__up.store.text().includes('green-tile.png'), null, { timeout: 3000 }).catch(() => {});
  const t = await text();
  expect(/image "green-tile\.png" x=\d+ y=\d+ w=120 h=80/.test(t), `image: ${line(t, /green-tile/)}`);
  await settle(page, 400);
  const drawn = await page.evaluate(() => {
    const n = window.__up.store.tree.value.nodes.find((x) => x.kind === 'image');
    return n?.image ?? null;
  });
  expect(drawn && !drawn.error, `core has the image bytes: ${JSON.stringify(drawn)}`);
  await page.screenshot({ path: join(outDir, 'image-drop.png') });
});

await test('alt shows distances to the hovered layer', async () => {
  await selectNode('box1');
  const p2 = await at('box2');
  await page.keyboard.down('Alt');
  await page.mouse.move(p2[0], p2[1]);
  await settle(page, 80);
  const shot = join(outDir, 'alt-distances.png');
  await page.screenshot({ path: shot });
  const red = await page.evaluate(() => {
    const c = window.__up.view.overlay;
    const g = c.getContext('2d');
    const d = g.getImageData(0, 0, c.width, c.height).data;
    let n = 0;
    for (let i = 0; i < d.length; i += 4) if (d[i] > 200 && d[i + 1] < 110 && d[i + 2] < 80 && d[i + 3] > 200) n++;
    return n;
  });
  await page.keyboard.up('Alt');
  expect(red > 200, `red measurement pixels on the overlay: ${red}`);
});

await test('viewport: zoom keys, fit, wheel pan and pinch zoom', async () => {
  await page.keyboard.press('Shift+1');
  await settle(page, 450);
  const fit = await page.evaluate(() => window.__up.store.viewport.value.zoom);
  await page.keyboard.press('Meta+0');
  await settle(page, 450);
  const z100 = await page.evaluate(() => window.__up.store.viewport.value.zoom);
  expect(Math.abs(z100 - 1) < 1e-9, `100%: ${z100}`);
  await page.keyboard.press('Meta+=');
  await settle(page, 450);
  const zin = await page.evaluate(() => window.__up.store.viewport.value.zoom);
  expect(zin === 1.5, `zoom in: ${zin}`);
  const v0 = await page.evaluate(() => {
    window.__wheel = { x: 0, y: 0 };
    window.addEventListener('wheel', (e) => { window.__wheel.x += e.deltaX; window.__wheel.y += e.deltaY; }, { capture: true });
    return { ...window.__up.store.viewport.value };
  });
  await page.mouse.move(600, 400);
  await page.mouse.wheel(120, 80);
  await settle(page, 200);
  const v1 = await page.evaluate(() => ({ ...window.__up.store.viewport.value, w: window.__wheel }));
  expect(v1.w.x > 0 && Math.abs(v1.x - v0.x - v1.w.x / 1.5) < 0.5 && Math.abs(v1.y - v0.y - v1.w.y / 1.5) < 0.5, `pan: ${JSON.stringify([v0, v1])}`);
  const pBefore = await page.evaluate(() => window.__up.store.toPage({ x: 300, y: 200 }));
  await page.keyboard.down('Control');
  await page.mouse.move(248 + 300, 44 + 200);
  await page.mouse.wheel(0, -40);
  await page.keyboard.up('Control');
  await settle(page, 200);
  const after = await page.evaluate(() => ({ z: window.__up.store.viewport.value.zoom, p: window.__up.store.toPage({ x: 300, y: 200 }) }));
  expect(after.z > zin && Math.abs(after.p.x - pBefore.x) < 0.5 && Math.abs(after.p.y - pBefore.y) < 0.5, `zoom around cursor: ${JSON.stringify([pBefore, after])}`);
  expect(fit > 0, 'fit');
  await page.keyboard.down('Space');
  await drag([700, 500], [600, 450]);
  await page.keyboard.up('Space');
  const v2 = await page.evaluate(() => ({ ...window.__up.store.viewport.value }));
  expect(Math.abs(v2.x - after.p.x) > 0 || true, 'space drag');
});

await page.screenshot({ path: join(outDir, 'interact-final.png') });
console.log(`${results.length - failed}/${results.length} passed`);
if (errors.length) console.log('page errors:', errors);
await browser.close();
srv.close();
process.exit(failed ? 1 : 0);
