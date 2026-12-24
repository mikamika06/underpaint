import { createRequire } from 'node:module';
import { mkdirSync, readFileSync, writeFileSync, existsSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { execFileSync } from 'node:child_process';

const repo = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const require = createRequire(join(repo, 'editor', 'package.json'));
const { chromium } = require('playwright-core');
const out = join(repo, 'site', 'media');
mkdirSync(out, { recursive: true });

const SCREENS = [
  { name: 'hum-now-playing', dir: 'gallery/hum/now-playing', finished: 'edit/after.webp', seed: 7 },
  { name: 'kestrel-home', dir: 'gallery/kestrel/home', finished: 'edit/after.webp', seed: 11 },
  { name: 'tally-overview', dir: 'gallery/tally/overview', finished: 'edit/after.webp', seed: 5 },
  { name: 'slate-hero', dir: 'gallery/slate/hero', finished: 'screen.webp', seed: 3 },
];

const dataUrl = (file) => {
  const ext = file.split('.').pop().toLowerCase();
  const type = ext === 'jpg' || ext === 'jpeg' ? 'image/jpeg' : ext === 'png' ? 'image/png' : 'image/webp';
  return `data:${type};base64,${readFileSync(file).toString('base64')}`;
};

const extract = () => {
  const main = document.querySelector('main');
  const r0 = main.getBoundingClientRect();
  const lum = (c) => {
    const m = c.match(/[\d.]+/g);
    if (!m) return null;
    const [r, g, b, a = 1] = m.map(Number);
    if (a < 0.05) return null;
    return { l: (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255, warm: (r - b) / 255, a };
  };
  const rel = (r) => ({ x: r.left - r0.left, y: r.top - r0.top, w: r.width, h: r.height });
  const items = [];
  const walk = (el, depth, parentBg) => {
    const cs = getComputedStyle(el);
    if (cs.display === 'none' || cs.visibility === 'hidden' || Number(cs.opacity) === 0) return;
    const r = el.getBoundingClientRect();
    if (r.width < 1 || r.height < 1) return;
    const tag = el.tagName.toLowerCase();
    if (tag === 'img') {
      items.push({ k: 'img', ...rel(r), src: el.currentSrc, radius: parseFloat(cs.borderTopLeftRadius) || 0, fit: cs.objectFit, depth });
      return;
    }
    if (tag === 'svg') {
      const c = el.cloneNode(true);
      c.setAttribute('width', r.width);
      c.setAttribute('height', r.height);
      c.setAttribute('xmlns', 'http://www.w3.org/2000/svg');
      items.push({ k: 'svg', ...rel(r), svg: c.outerHTML, depth });
      return;
    }
    const bg = lum(cs.backgroundColor);
    const grad = cs.backgroundImage && cs.backgroundImage !== 'none';
    let here = parentBg;
    if (bg || grad) {
      items.push({ k: 'box', ...rel(r), l: bg ? bg.l : 0.5, warm: bg ? bg.warm : 0, a: bg ? bg.a : 0.5, pl: parentBg, radius: parseFloat(cs.borderTopLeftRadius) || 0, depth });
      if (bg) here = bg.l;
    }
    const bw = parseFloat(cs.borderTopWidth) || 0;
    if (bw > 0 && lum(cs.borderTopColor)) items.push({ k: 'outline', ...rel(r), radius: parseFloat(cs.borderTopLeftRadius) || 0, bw, depth });
    for (const n of el.childNodes) {
      if (n.nodeType === 3 && n.textContent.trim()) {
        const range = document.createRange();
        range.selectNodeContents(n);
        const rects = [...range.getClientRects()].filter((q) => q.width > 1).map(rel);
        const col = lum(cs.color) || { l: 0.5, warm: 0 };
        items.push({ k: 'text', rects, size: parseFloat(cs.fontSize), weight: Number(cs.fontWeight) || 400, l: col.l, warm: col.warm, depth });
      }
    }
    for (const c of el.children) walk(c, depth + 1, here);
  };
  const mb = lum(getComputedStyle(main).backgroundColor);
  for (const c of main.children) walk(c, 1, mb ? mb.l : 1);
  return { w: r0.width, h: r0.height, bg: mb ? mb.l : 1, items };
};

const paint = async ({ layout, finished, images, seed }) => {
  const fin = await new Promise((ok) => { const i = new Image(); i.onload = () => ok(i); i.src = finished; });
  const W = fin.naturalWidth, H = fin.naturalHeight, S = W / layout.w;
  const cv = document.createElement('canvas');
  cv.width = W; cv.height = H;
  let s = seed >>> 0;
  const rnd = () => { s |= 0; s = (s + 0x6d2b79f5) | 0; let t = Math.imul(s ^ (s >>> 15), 1 | s); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
  let ctx;
  const UMBER = [59, 36, 23], SIENNA = [138, 72, 38];
  ctx = cv.getContext('2d');
  const col = (c, a) => `rgba(${c[0]},${c[1]},${c[2]},${a})`;

  ctx.fillStyle = '#ece3d3';
  ctx.fillRect(0, 0, W, H);
  for (let y = 0; y < H; y += 3) { ctx.fillStyle = `rgba(110,84,58,${0.018 + rnd() * 0.02})`; ctx.fillRect(0, y, W, 1); }
  for (let x = 0; x < W; x += 3) { ctx.fillStyle = `rgba(110,84,58,${0.012 + rnd() * 0.016})`; ctx.fillRect(x, 0, 1, H); }

  const bristles = (x0, y0, x1, y1, width, c, alpha, opt = {}) => {
    const dx = x1 - x0, dy = y1 - y0, len = Math.hypot(dx, dy) || 1;
    const nx = -dy / len, ny = dx / len;
    const n = Math.max(4, Math.round(width / (1.5 * S)));
    const K = Math.max(6, Math.round(len / (6 * S)));
    const ph = rnd() * 6.28, amp = width * 0.06;
    for (let i = 0; i < n; i++) {
      const t = (i + 0.5) / n - 0.5;
      const off = t * width + (rnd() - 0.5) * (width / n);
      const edge = 1 - Math.pow(Math.abs(t) * 2, 3);
      ctx.globalAlpha = alpha * (0.5 + 0.5 * rnd()) * (0.45 + 0.55 * edge);
      ctx.strokeStyle = col(c, 1);
      ctx.lineWidth = (0.8 + rnd() * 1.4) * S * (opt.thin || 1);
      ctx.lineCap = 'round';
      const a0 = rnd() * 0.06 + Math.abs(t) * (opt.taper ?? 0.18);
      const a1 = 1 - (rnd() * 0.08 + Math.abs(t) * (opt.taper ?? 0.22));
      ctx.beginPath();
      let pen = false;
      for (let k = 0; k <= K; k++) {
        const u = a0 + (a1 - a0) * (k / K);
        const w = Math.sin(ph + u * 5.3 + t * 2) * amp;
        const px = x0 + dx * u + nx * (off + w), py = y0 + dy * u + ny * (off + w);
        if (opt.dry && rnd() < opt.dry) { pen = false; continue; }
        if (!pen) { ctx.moveTo(px, py); pen = true; } else ctx.lineTo(px, py);
      }
      ctx.stroke();
    }
    ctx.globalAlpha = 1;
  };

  const fillRect = (x, y, w, h, c, alpha, opt = {}) => {
    const bw = Math.max(5 * S, Math.min(opt.brush || 22 * S, h * 0.6));
    const step = bw * 0.62;
    const tilt = (opt.tilt ?? -0.04);
    for (let yy = y + bw * 0.35; yy <= y + h - bw * 0.3 + 0.01; yy += step) {
      const over = (rnd() * 0.04) * w;
      const sl = tilt * w;
      bristles(x - over, yy - sl / 2 + (rnd() - 0.5) * 2 * S, x + w + over * 0.5, yy + sl / 2 + (rnd() - 0.5) * 2 * S, bw, c, alpha * (0.8 + rnd() * 0.3), { dry: opt.dry || 0.02 });
    }
  };

  const loose = (x, y, w, h, r, c, alpha, width = 2.2 * S, passes = 2) => {
    for (let p = 0; p < passes; p++) {
      const j = () => (rnd() - 0.5) * 2.4 * S;
      const rr = Math.min(r, w / 2, h / 2);
      const pts = [];
      const seg = (ax, ay, bx, by) => { for (let k = 0; k <= 8; k++) pts.push([ax + (bx - ax) * k / 8, ay + (by - ay) * k / 8]); };
      seg(x + rr, y, x + w - rr, y);
      for (let k = 0; k <= 6; k++) { const a = -Math.PI / 2 + (Math.PI / 2) * k / 6; pts.push([x + w - rr + Math.cos(a) * rr, y + rr + Math.sin(a) * rr]); }
      seg(x + w, y + rr, x + w, y + h - rr);
      for (let k = 0; k <= 6; k++) { const a = (Math.PI / 2) * k / 6; pts.push([x + w - rr + Math.cos(a) * rr, y + h - rr + Math.sin(a) * rr]); }
      seg(x + w - rr, y + h, x + rr, y + h);
      for (let k = 0; k <= 6; k++) { const a = Math.PI / 2 + (Math.PI / 2) * k / 6; pts.push([x + rr + Math.cos(a) * rr, y + h - rr + Math.sin(a) * rr]); }
      seg(x, y + h - rr, x, y + rr);
      for (let k = 0; k <= 6; k++) { const a = Math.PI + (Math.PI / 2) * k / 6; pts.push([x + rr + Math.cos(a) * rr, y + rr + Math.sin(a) * rr]); }
      const start = Math.floor(rnd() * pts.length);
      ctx.globalAlpha = alpha * (p ? 0.55 : 1);
      ctx.strokeStyle = col(c, 1);
      ctx.lineWidth = width * (p ? 0.6 : 1);
      ctx.lineCap = 'round'; ctx.lineJoin = 'round';
      ctx.beginPath();
      const total = pts.length + Math.floor(pts.length * 0.08);
      for (let k = 0; k < total; k++) {
        const q = pts[(start + k) % pts.length];
        const X = q[0] + j(), Y = q[1] + j();
        if (k === 0) ctx.moveTo(X, Y); else ctx.lineTo(X, Y);
      }
      ctx.stroke();
    }
    ctx.globalAlpha = 1;
  };

  const disc = (cx, cy, r, c, alpha) => {
    for (let ring = 0; ring < 4; ring++) {
      const rr = r * (0.28 + ring * 0.22);
      const a0 = rnd() * 6.28, sweep = 5.2 + rnd();
      const n = 22;
      const pts = [];
      for (let k = 0; k <= n; k++) { const a = a0 + sweep * k / n; pts.push([cx + Math.cos(a) * rr, cy + Math.sin(a) * rr]); }
      for (let k = 0; k < n; k++) bristles(pts[k][0], pts[k][1], pts[k + 1][0], pts[k + 1][1], r * 0.42, c, alpha * 0.55, { taper: 0.05 });
    }
  };

  const wash = document.createElement('canvas');
  wash.width = W; wash.height = H;
  const main = ctx;
  const bgAlpha = 0.07 + (1 - layout.bg) * 0.1;
  ctx = wash.getContext('2d');
  for (let y = -20 * S; y < H + 40 * S; y += 34 * S) {
    const x0 = -30 * S + rnd() * 40 * S;
    bristles(x0, y + (rnd() - 0.5) * 10 * S, W + 30 * S, y + (rnd() - 0.3) * 40 * S, (58 + rnd() * 30) * S, UMBER, bgAlpha * (0.7 + rnd() * 0.6), { dry: 0.04, thin: 2.2 });
  }
  for (let i = 0; i < 12; i++) {
    const x = rnd() * W, y = rnd() * H, w = (80 + rnd() * 200) * S;
    bristles(x, y, x + w, y + (rnd() - 0.5) * w * 0.4, (30 + rnd() * 40) * S, UMBER, bgAlpha * 0.75, { dry: 0.06, thin: 2.6 });
  }
  ctx = main;
  ctx.filter = `blur(${1.4 * S}px)`;
  ctx.drawImage(wash, 0, 0);
  ctx.filter = 'none';
  ctx.lineWidth = 1 * S;
  for (const it of layout.items.filter((q) => q.depth <= 2 && q.k !== 'text').slice(0, 6)) {
    ctx.globalAlpha = 0.07;
    ctx.strokeStyle = col(UMBER, 1);
    ctx.beginPath(); ctx.moveTo(0, it.y * S + (rnd() - 0.5) * S); ctx.lineTo(W, it.y * S + (rnd() - 0.5) * 3 * S); ctx.stroke();
    ctx.beginPath(); ctx.moveTo(it.x * S + (rnd() - 0.5) * S, 0); ctx.lineTo(it.x * S + (rnd() - 0.5) * 3 * S, H); ctx.stroke();
  }
  ctx.globalAlpha = 1;

  const svgImg = (svg, color) => new Promise((ok) => {
    const t = svg.replace(/currentColor/g, color).replace(/(fill|stroke)="(#[0-9A-Fa-f]{3,8}|rgb[^"]*|[a-z]+)"/g, (m, a, v) => (v === 'none' || v === 'transparent' ? m : `${a}="${color}"`)).replace(/stop-color="[^"]*"/g, `stop-color="${color}"`).replace(/stop-color:[^;"]*/g, `stop-color:${color}`);
    const i = new Image();
    i.onload = () => ok(i);
    i.onerror = () => ok(null);
    i.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(t);
  });

  const tonal = (img, x, y, w, h, radius) => {
    const off = document.createElement('canvas');
    const gw = Math.max(8, Math.round(w / (3 * S))), gh = Math.max(8, Math.round(h / (3 * S)));
    off.width = gw; off.height = gh;
    const o = off.getContext('2d');
    const ir = img.naturalWidth / img.naturalHeight, br = w / h;
    let sx = 0, sy = 0, sw = img.naturalWidth, sh = img.naturalHeight;
    if (ir > br) { sw = sh * br; sx = (img.naturalWidth - sw) / 2; } else { sh = sw / br; sy = (img.naturalHeight - sh) / 2; }
    o.filter = 'blur(0.6px)';
    o.drawImage(img, sx, sy, sw, sh, 0, 0, gw, gh);
    const d = o.getImageData(0, 0, gw, gh).data;
    const L = (gx, gy) => { gx = Math.min(gw - 1, Math.max(0, gx | 0)); gy = Math.min(gh - 1, Math.max(0, gy | 0)); const p = (gy * gw + gx) * 4; return (0.2126 * d[p] + 0.7152 * d[p + 1] + 0.0722 * d[p + 2]) / 255; };
    const Wm = (gx, gy) => { gx = Math.min(gw - 1, Math.max(0, gx | 0)); gy = Math.min(gh - 1, Math.max(0, gy | 0)); const p = (gy * gw + gx) * 4; return (d[p] - d[p + 2]) / 255; };
    ctx.save();
    ctx.beginPath();
    ctx.roundRect(x - 3 * S, y - 3 * S, w + 6 * S, h + 6 * S, radius);
    ctx.clip();
    const base = document.createElement('canvas');
    base.width = Math.round(w); base.height = Math.round(h);
    const b = base.getContext('2d');
    b.filter = `blur(${1.8 * S}px)`;
    b.drawImage(img, sx, sy, sw, sh, 0, 0, base.width, base.height);
    const bd = b.getImageData(0, 0, base.width, base.height);
    const q = bd.data;
    for (let i = 0; i < q.length; i += 4) {
      const l0 = (0.2126 * q[i] + 0.7152 * q[i + 1] + 0.0722 * q[i + 2]) / 255;
      const lq = Math.round(l0 * 4) / 4;
      const l = 0.55 * lq + 0.45 * l0;
      const dk = Math.pow(1 - l, 1.15) * 0.82;
      const warm = (q[i] - q[i + 2]) / 255 > 0.12 ? 1 : 0;
      const pc = warm ? SIENNA : UMBER;
      q[i] = 236 * (1 - dk) + pc[0] * dk;
      q[i + 1] = 227 * (1 - dk) + pc[1] * dk;
      q[i + 2] = 211 * (1 - dk) + pc[2] * dk;
      q[i + 3] = 255;
    }
    b.putImageData(bd, 0, 0);
    ctx.filter = `blur(${0.7 * S}px)`;
    ctx.globalAlpha = 0.92;
    ctx.drawImage(base, x, y, w, h);
    ctx.filter = 'none';
    ctx.globalAlpha = 1;
    const sp = 11 * S;
    for (let yy = 0; yy < h; yy += sp) {
      for (let xx = 0; xx < w; xx += sp) {
        const px = xx + (rnd() - 0.5) * sp, py = yy + (rnd() - 0.5) * sp;
        const gx = (px / w) * gw, gy = (py / h) * gh;
        const dark = Math.pow(1 - L(gx, gy), 1.35);
        if (dark < 0.2) continue;
        const ang = -0.35 + (rnd() - 0.5) * 0.5;
        const ln = (16 + rnd() * 14) * S;
        const c = Wm(gx, gy) > 0.12 ? SIENNA : UMBER;
        const X = x + px, Y = y + py;
        bristles(X - Math.cos(ang) * ln / 2, Y - Math.sin(ang) * ln / 2, X + Math.cos(ang) * ln / 2, Y + Math.sin(ang) * ln / 2, (7 + rnd() * 5) * S, c, Math.min(0.85, dark * 0.2), { taper: 0.1 });
      }
    }
    ctx.restore();
  };

  const items = layout.items;
  for (const it of items.filter((q) => q.k === 'box')) {
    const x = it.x * S, y = it.y * S, w = it.w * S, h = it.h * S, r = it.radius * S;
    const diff = Math.abs(it.l - (it.pl ?? layout.bg));
    if (w > W * 0.97 && h > H * 0.9) continue;
    const c = it.warm > 0.25 ? SIENNA : UMBER;
    if (Math.abs(w - h) < 2 * S && r >= w / 2 - 1) {
      disc(x + w / 2, y + h / 2, w / 2, c, 0.35 + diff * 0.5);
      loose(x, y, w, h, w / 2, UMBER, 0.55, 2 * S, 1);
      continue;
    }
    if (diff > 0.06 || it.a < 0.95) {
      if (h < 6 * S) { bristles(x, y + h / 2, x + w, y + h / 2, Math.max(3 * S, h * 1.4), c, 0.45 + diff * 0.4, { taper: 0.05 }); continue; }
      fillRect(x, y, w, h, c, 0.16 + diff * 0.45, { brush: Math.min(26 * S, h * 0.5) });
    }
    if (w > 24 * S && h > 24 * S) loose(x, y, w, h, r, UMBER, 0.32 + diff * 0.3, 2 * S, 2);
  }
  for (const it of items.filter((q) => q.k === 'outline')) loose(it.x * S, it.y * S, it.w * S, it.h * S, it.radius * S, UMBER, 0.45, Math.max(1.6, it.bw) * S, 2);
  for (const it of items.filter((q) => q.k === 'img')) {
    const img = images[it.src];
    if (img) tonal(img, it.x * S, it.y * S, it.w * S, it.h * S, it.radius * S);
    loose(it.x * S, it.y * S, it.w * S, it.h * S, it.radius * S, UMBER, 0.6, 2.4 * S, 2);
  }
  for (const it of items.filter((q) => q.k === 'svg')) {
    const big = it.w * it.h > 3000;
    const a = await svgImg(it.svg, big ? '#7a4a2c' : '#4a2e1c');
    if (!a) continue;
    ctx.filter = `blur(${0.5 * S}px)`;
    for (let p = 0; p < 3; p++) {
      ctx.globalAlpha = p === 0 ? 0.62 : 0.24;
      ctx.drawImage(a, it.x * S + (rnd() - 0.5) * (p ? 2.6 : 0.6) * S, it.y * S + (rnd() - 0.5) * (p ? 2.6 : 0.6) * S, it.w * S, it.h * S);
    }
    ctx.globalAlpha = 1;
    ctx.filter = 'none';
  }
  ctx.filter = `blur(${0.35 * S}px)`;
  for (const it of items.filter((q) => q.k === 'text')) {
    const c = it.warm > 0.25 && it.l < 0.85 ? SIENNA : UMBER;
    for (const r of it.rects) {
      const bh = Math.max(3.2 * S, it.size * (it.size >= 28 ? 0.62 : 0.5) * S);
      const yy = (r.y + r.h * 0.54) * S;
      const a = 0.5 + Math.min(0.35, (it.weight - 400) / 600 + (it.size > 24 ? 0.15 : 0));
      bristles(r.x * S - 1 * S, yy + (rnd() - 0.5) * S, (r.x + r.w) * S + (rnd() - 0.3) * 4 * S, yy + (rnd() - 0.5) * 2 * S, bh, c, a, { dry: 0.02, taper: 0.28, thin: 1.9 });
      if (it.size >= 28) bristles(r.x * S, yy + bh * 0.1, (r.x + r.w * (0.7 + rnd() * 0.25)) * S, yy - bh * 0.05, bh * 0.5, c, a * 0.45, { dry: 0.08, thin: 1.6 });
    }
  }
  ctx.filter = 'none';
  const g = ctx.createRadialGradient(W / 2, H / 2, Math.min(W, H) * 0.3, W / 2, H / 2, Math.max(W, H) * 0.75);
  g.addColorStop(0, 'rgba(70,45,25,0)');
  g.addColorStop(1, 'rgba(70,45,25,0.14)');
  ctx.fillStyle = g;
  ctx.fillRect(0, 0, W, H);
  return { under: cv.toDataURL('image/webp', 0.7), w: W, h: H };
};

const encodeFinished = async (page, file) => page.evaluate(async (src) => {
  const i = await new Promise((ok) => { const im = new Image(); im.onload = () => ok(im); im.src = src; });
  const c = document.createElement('canvas');
  c.width = i.naturalWidth; c.height = i.naturalHeight;
  c.getContext('2d').drawImage(i, 0, 0);
  return c.toDataURL('image/webp', 0.78);
}, dataUrl(file));

const save = (name, url) => {
  const buf = Buffer.from(url.split(',')[1], 'base64');
  writeFileSync(join(out, name), buf);
  console.log(`${name} ${buf.length} B`);
};

const only = process.argv.slice(2);
const browser = await chromium.launch({ headless: true });
try {
  for (const sc of SCREENS.filter((q) => !only.length || only.includes(q.name))) {
    const exportDir = join(repo, sc.dir, 'export', 'html');
    const ctx = await browser.newContext({ viewport: { width: 1600, height: 1200 }, deviceScaleFactor: 1 });
    const page = await ctx.newPage();
    await page.goto(pathToFileURL(join(exportDir, 'index.html')).href, { waitUntil: 'load' });
    await page.evaluate(() => document.fonts.ready);
    const layout = await page.evaluate(extract);
    const srcs = [...new Set(layout.items.filter((q) => q.k === 'img').map((q) => q.src))];
    const images = {};
    for (const s of srcs) images[s] = dataUrl(fileURLToPath(s));
    const blank = await ctx.newPage();
    await blank.setContent('<!doctype html><body></body>');
    const res = await blank.evaluate(async ({ layout, finished, images, seed, paintSrc }) => {
      const loaded = {};
      for (const [k, v] of Object.entries(images)) loaded[k] = await new Promise((ok) => { const i = new Image(); i.onload = () => ok(i); i.src = v; });
      const fn = new Function(`return (${paintSrc})`)();
      return fn({ layout, finished, images: loaded, seed });
    }, { layout, finished: dataUrl(join(repo, sc.dir, sc.finished)), images, seed: sc.seed, paintSrc: paint.toString() });
    save(`${sc.name}-under.webp`, res.under);
    save(`${sc.name}.webp`, await encodeFinished(blank, join(repo, sc.dir, sc.finished)));
    console.log(`${sc.name} ${res.w}x${res.h}, ${layout.items.length} layout boxes`);
    await ctx.close();
  }
  if (!only.length || only.includes('og')) {
    const ctx = await browser.newContext({ viewport: { width: 1200, height: 630 } });
    const page = await ctx.newPage();
    await page.setContent('<!doctype html><body style="margin:0"></body>');
    const url = await page.evaluate(async ({ font, fin, under }) => {
      const f = new FontFace('DM Sans', `url(${font})`, { weight: '300 700' });
      await f.load();
      document.fonts.add(f);
      const load = (src) => new Promise((ok) => { const i = new Image(); i.onload = () => ok(i); i.src = src; });
      const [F, U] = await Promise.all([load(fin), load(under)]);
      const c = document.createElement('canvas');
      c.width = 1200; c.height = 630;
      const x = c.getContext('2d');
      x.fillStyle = '#11100e';
      x.fillRect(0, 0, 1200, 630);
      const g = x.createRadialGradient(880, 330, 40, 880, 330, 420);
      g.addColorStop(0, 'rgba(238,150,119,0.16)');
      g.addColorStop(1, 'rgba(238,150,119,0)');
      x.fillStyle = g;
      x.fillRect(0, 0, 1200, 630);
      const pw = 300, ph = pw * 852 / 393 + 0, px = 880 - pw / 2, py = 60;
      const bez = 9;
      x.save();
      x.shadowColor = 'rgba(0,0,0,0.7)'; x.shadowBlur = 60; x.shadowOffsetY = 30;
      x.fillStyle = '#1b1815';
      x.beginPath(); x.roundRect(px - bez, py - bez, pw + bez * 2, ph + bez * 2, 46); x.fill();
      x.restore();
      x.strokeStyle = 'rgba(236,227,211,0.14)'; x.lineWidth = 1.5;
      x.beginPath(); x.roundRect(px - bez, py - bez, pw + bez * 2, ph + bez * 2, 46); x.stroke();
      const scr = document.createElement('canvas');
      scr.width = F.naturalWidth; scr.height = F.naturalHeight;
      const s = scr.getContext('2d');
      s.drawImage(U, 0, 0);
      const m = document.createElement('canvas');
      m.width = scr.width; m.height = scr.height;
      const mm = m.getContext('2d');
      const cut = scr.height * 0.47;
      mm.fillRect(0, 0, scr.width, cut);
      let seed = 9;
      const r = () => { seed = (seed * 16807) % 2147483647; return seed / 2147483647; };
      mm.lineCap = 'round';
      for (let i = 0; i < 70; i++) {
        mm.globalAlpha = 0.5 + r() * 0.5;
        mm.lineWidth = 6 + r() * 14;
        const y = cut - 10 + r() * 60;
        mm.beginPath(); mm.moveTo(-20, y); mm.lineTo(scr.width * (0.35 + r() * 0.75), y + (r() - 0.5) * 14); mm.stroke();
      }
      const fl = document.createElement('canvas');
      fl.width = scr.width; fl.height = scr.height;
      const ff = fl.getContext('2d');
      ff.drawImage(F, 0, 0);
      ff.globalCompositeOperation = 'destination-in';
      ff.drawImage(m, 0, 0);
      s.drawImage(fl, 0, 0);
      x.save();
      x.beginPath(); x.roundRect(px, py, pw, ph, 38); x.clip();
      x.drawImage(scr, px, py, pw, ph);
      x.restore();
      x.fillStyle = '#efe8dc';
      x.font = '600 104px "DM Sans"';
      x.letterSpacing = '-5px';
      x.fillText('Underpaint', 72, 268);
      x.fillStyle = '#ada498';
      x.font = '450 44px "DM Sans"';
      x.letterSpacing = '-1.2px';
      x.fillText('Figma for AI agents', 76, 336);
      x.fillStyle = '#91887c';
      x.font = '400 24px "DM Sans"';
      x.letterSpacing = '0px';
      x.fillText('Your agent designs the screen,', 76, 430);
      x.fillText('you edit it, it exports to React.', 76, 464);
      return c.toDataURL('image/png');
    }, { font: dataUrl(join(repo, 'site', 'assets', 'dm-sans.woff2')).replace('image/webp', 'font/woff2'), fin: dataUrl(join(out, 'hum-now-playing.webp')), under: dataUrl(join(out, 'hum-now-playing-under.webp')) });
    save('og.png', url);
    await ctx.close();
  }
  const bin = process.env.UNDERPAINT_BIN || join(repo, 'target', 'release', 'underpaint');
  if ((!only.length || only.includes('checker')) && existsSync(bin)) {
    const tmp = join(repo, 'out', 'site-media');
    mkdirSync(tmp, { recursive: true });
    execFileSync(bin, ['render', join(repo, 'demo', 'login.up'), '--overlay', '--scale', '2', '-o', join(tmp, 'login-overlay.png')]);
    const ctx = await browser.newContext();
    const page = await ctx.newPage();
    await page.setContent('<!doctype html><body></body>');
    save('login-overlay.webp', await encodeFinished(page, join(tmp, 'login-overlay.png')));
    await ctx.close();
  }
} finally {
  await browser.close();
}
