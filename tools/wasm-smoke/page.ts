import { loadCore, type Core, type Doc } from '../../editor/src/core/wasm';
import type { RenderTree } from '../../editor/src/state/types';
import { drawTree } from './draw';

const CORPUS = [
  '01-login', '02-signup', '03-settings', '04-pricing', '05-dashboard', '06-messages',
  '07-profile', '08-checkout', '09-onboarding', '10-product', '11-notifications', '13-search',
];

const median = (v: number[]): number => {
  const s = [...v].sort((a, b) => a - b);
  return s[Math.floor(s.length / 2)];
};
const r2 = (v: number): number => Math.round(v * 100) / 100;

function timeIt(n: number, f: () => void): number[] {
  const out: number[] = [];
  for (let i = 0; i < n; i++) {
    const t = performance.now();
    f();
    out.push(performance.now() - t);
  }
  return out;
}

function suffixComponents(src: string, k: number): string {
  return src
    .split('\n')
    .map((l) => l.replace(/^(component )([A-Z]\w*)/, `$1$2K${k}`).replace(/^(\s+)([A-Z]\w*)(?=\s|$)/, `$1$2K${k}`))
    .join('\n');
}

function shift(src: string): string {
  return src
    .split('\n')
    .map((l) => (l.length ? '  ' + l : l))
    .join('\n');
}

async function loadImages(core: Core, text: string, base: string, images: Map<string, ImageBitmap>): Promise<number> {
  const srcs = new Set<string>();
  for (const m of text.matchAll(/\bimage\s+(?:[A-Za-z_][\w.-]*\s+)?"([^"]+)"/g)) srcs.add(m[1]);
  let n = 0;
  for (const src of srcs) {
    const res = await fetch(`/files/${base}/${src}`);
    if (!res.ok) continue;
    const bytes = new Uint8Array(await res.arrayBuffer());
    core.addImage(src, bytes);
    images.set(src, await createImageBitmap(new Blob([bytes])));
    n++;
  }
  return n;
}

function paint(core: Core, tree: RenderTree, images: Map<string, ImageBitmap>, id: string, scale: number): { w: number; h: number; draw_ms: number } {
  let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
  for (const n of tree.nodes) {
    if (n.parent !== null) continue;
    x0 = Math.min(x0, n.bbox[0]);
    y0 = Math.min(y0, n.bbox[1]);
    x1 = Math.max(x1, n.bbox[0] + n.bbox[2]);
    y1 = Math.max(y1, n.bbox[1] + n.bbox[3]);
  }
  const pad = 40;
  const w = Math.ceil((x1 - x0 + 2 * pad) * scale);
  const h = Math.ceil((y1 - y0 + 2 * pad) * scale);
  const c = document.createElement('canvas');
  c.id = id;
  c.width = w;
  c.height = h;
  c.style.display = 'block';
  document.body.appendChild(c);
  const ctx = c.getContext('2d')!;
  ctx.fillStyle = tree.bg;
  ctx.fillRect(0, 0, w, h);
  ctx.setTransform(scale, 0, 0, scale, (pad - x0) * scale, (pad - y0) * scale);
  const t = performance.now();
  drawTree(ctx, core, tree, images, scale);
  return { w, h, draw_ms: r2(performance.now() - t) };
}

async function run(): Promise<Record<string, unknown>> {
  const res: Record<string, unknown> = { ua: navigator.userAgent };
  const checks: string[] = [];
  const ok = (cond: boolean, what: string) => {
    if (!cond) throw new Error(`failed: ${what}`);
    checks.push(what);
  };
  let t = performance.now();
  const core = await loadCore('/underpaint.wasm');
  res.load_ms = r2(performance.now() - t);
  res.core = core.version;

  const login = await (await fetch('/files/demo/login.up')).text();
  t = performance.now();
  const doc: Doc = core.open(login);
  res.open_login_ms = r2(performance.now() - t);
  const page = doc.pages[0].id;
  t = performance.now();
  const tree = doc.renderTree(page);
  res.login_first_tree_ms = r2(performance.now() - t);
  res.login_tree_ms_median = r2(median(timeIt(30, () => doc.renderTree(page))));
  res.login_nodes = tree.nodes.length;
  const frame = tree.frames[0];
  const signin = tree.nodes.find((n) => n.path === 'Login/page/actions/signin')!;
  ok(signin.w === 68, 'signin starts 68 px wide');
  const before = doc.check(frame);
  const label = tree.nodes.find((n) => n.path === 'Login/page/actions/signin/label')!;
  ok(before.defects.some((d) => d.check === 'overflow' && d.node?.id === label.id), 'check reports the signin label overflow with its node id');
  t = performance.now();
  const ap = doc.apply([{ op: 'set', id: signin.id, props: { w: '120' } }]);
  res.apply_ms = r2(performance.now() - t);
  ok(ap.ok && ap.changed[0] === signin.id, 'apply set w=120 by id');
  ok(doc.renderTree(page).nodes.find((n) => n.id === signin.id)!.w === 120, 'render tree shows w=120');
  ok(!doc.check(frame).defects.some((d) => d.check === 'overflow'), 'overflow gone after the op');
  t = performance.now();
  const u = doc.undo();
  res.undo_ms = r2(performance.now() - t);
  ok(u.ok && !u.can_undo && u.can_redo, 'undo');
  ok(doc.renderTree(page).nodes.find((n) => n.id === signin.id)!.w === 68, 'undo restores 68');
  ok(doc.redo().ok && doc.renderTree(page).nodes.find((n) => n.id === signin.id)!.w === 120, 'redo gives 120 again');
  const bad = doc.apply([{ op: 'move', id: signin.id, parent: signin.id, index: 0 }]);
  ok(!bad.ok && bad.errors[0].msg.includes('into itself'), 'bad op is an error value');
  const rep = doc.replace(login.replace('"Welcome back"', '"Hello again"'));
  ok(rep.ok && rep.new.length === 0 && rep.removed.length === 0, 'external replace keeps every id');
  ok(doc.renderTree(page).nodes.find((n) => n.id === signin.id)!.w === 68, 'replace took the agent text');
  ok(doc.undo().ok && doc.renderTree(page).nodes.find((n) => n.id === signin.id)!.w === 120, 'the external change is one undo step');
  t = performance.now();
  const png = doc.png(frame, 2);
  res.png_2x_ms = r2(performance.now() - t);
  res.png = { w: png.w, h: png.h, bytes: png.bytes.length };
  let bin = '';
  for (const b of png.bytes) bin += String.fromCharCode(b);
  res.core_png_b64 = btoa(bin);
  ok(png.bytes[1] === 0x50 && png.w === 780, 'png 2x');
  const fonts = new Set<string>();
  let glyphCount = 0;
  for (const n of tree.nodes) for (const r of n.text?.runs ?? []) for (const g of r.glyphs) { fonts.add(`${r.font}#${g[0]}`); glyphCount++; }
  t = performance.now();
  for (const k of fonts) {
    const [f, gid] = k.split('#');
    core.glyphPath(f, Number(gid));
  }
  res.glyph_paths = { unique: fonts.size, total_glyphs: glyphCount, ms: r2(performance.now() - t) };
  const loginImages = new Map<string, ImageBitmap>();
  doc.undo();
  res.login_canvas = paint(core, doc.renderTree(page), loginImages, 'login', 2);

  const parts: string[] = [];
  for (let k = 0; k < CORPUS.length; k++) {
    const src = await (await fetch(`/files/tests/corpus-tuning/${CORPUS[k]}.up`)).text();
    parts.push(suffixComponents(src, k));
  }
  const joined = parts.join('\n');
  const images = new Map<string, ImageBitmap>();
  const loaded = await loadImages(core, joined, 'tests/corpus-tuning', images);
  t = performance.now();
  const big = core.open(joined);
  res.open_12_ms = r2(performance.now() - t);
  const bp = big.pages[0].id;
  t = performance.now();
  const first = big.renderTreeText(bp);
  res.tree12_first_ms = r2(performance.now() - t);
  const times = timeIt(20, () => big.renderTreeText(bp));
  const parse = timeIt(20, () => JSON.parse(first));
  const t12 = JSON.parse(first) as RenderTree & { diags: unknown[] };
  res.tree12 = {
    frames: t12.frames.length,
    nodes: t12.nodes.length,
    json_kb: Math.round(first.length / 1024),
    render_tree_ms_median: r2(median(times)),
    render_tree_ms_min: r2(Math.min(...times)),
    json_parse_ms_median: r2(median(parse)),
    images_loaded: loaded,
    diags: t12.diags.length,
  };
  const target = t12.frames[3];
  const drag = timeIt(30, () => {
    big.apply([{ op: 'set', id: target, props: { y: String(Math.round(Math.random() * 100)) } }], 'drag-1');
    JSON.parse(big.renderTreeText(bp));
  });
  res.drag_apply_plus_tree_ms_median = r2(median(drag));
  const u2 = big.undo();
  ok(u2.ok && !u2.can_undo, '30 merged drag batches are one undo step');
  res.tree12_canvas = paint(core, JSON.parse(big.renderTreeText(bp)) as RenderTree, images, 'page12', 0.5);
  res.checks = checks;
  return res;
}

(window as unknown as { __smoke: Promise<unknown> }).__smoke = run().catch((e: Error) => ({ error: String(e?.stack ?? e) }));
