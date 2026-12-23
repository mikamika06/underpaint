import { chromium } from 'playwright-core';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, writeFileSync, readFileSync, mkdirSync, copyFileSync } from 'node:fs';
import { join, resolve, dirname } from 'node:path';
import { tmpdir } from 'node:os';
import { fileURLToPath, pathToFileURL } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(process.env.UNDERPAINT_ROOT || join(here, '..'));
const bin = process.env.UNDERPAINT || join(root, 'target', 'release', 'underpaint');
const args = process.argv.slice(2);
const outIdx = args.indexOf('--out');
const outDir = resolve(outIdx >= 0 ? args[outIdx + 1] : join(here, 'out', 'effects'));
const only = args.filter((a, i) => !a.startsWith('-') && (outIdx < 0 || i !== outIdx + 1));
const fontUrl = pathToFileURL(join(root, 'assets', 'fonts', 'InterVariable.ttf')).href;
const image = join(root, 'tests', 'corpus-tuning', 'img', 'cover.jpg');

function polyPoints(n, w, h, star, inner) {
  const pts = [];
  const count = star ? n * 2 : n;
  for (let i = 0; i < count; i++) {
    const a = ((-90 + (360 * i) / count) * Math.PI) / 180;
    const r = star && i % 2 === 1 ? inner : 1;
    pts.push([Math.cos(a) * r, Math.sin(a) * r]);
  }
  const outer = star ? pts.filter((_, i) => i % 2 === 0) : pts;
  const xs = outer.map(p => p[0]), ys = outer.map(p => p[1]);
  const x0 = Math.min(...xs), x1 = Math.max(...xs), y0 = Math.min(...ys), y1 = Math.max(...ys);
  return pts.map(([x, y]) => `${((x - x0) * w) / (x1 - x0)},${((y - y0) * h) / (y1 - y0)}`).join(' ');
}

const stripes = ['#0EA5E9', '#F59E0B', '#10B981', '#F43F5E', '#6366F1', '#0F172A', '#EAB308'];
const stripeUp = stripes.map((c, i) => `  rect s${i} pos=abs x=${i * 40} y=0 w=40 h=180 fill=${c}`).join('\n');
const stripeHtml = stripes.map((c, i) => `<div style="left:${i * 40}px;top:0;width:40px;height:180px;background:${c}"></div>`).join('');

const cases = [
  {
    name: 'fills-stacked', bg: '#FFFFFF',
    up: `  rect a pos=abs x=30 y=40 w=220 h=100 radius=16 fill="#2563EB66;linear(90,#F59E0B,#10B981)"`,
    html: `<div style="left:30px;top:40px;width:220px;height:100px;border-radius:16px;background:linear-gradient(#2563EB66,#2563EB66),linear-gradient(90deg,#F59E0B,#10B981)"></div>`,
  },
  {
    name: 'linear-angle', bg: '#FFFFFF',
    up: `  rect a pos=abs x=30 y=30 w=220 h=120 fill="linear(135,#0EA5E9,#6366F1 60%,#F43F5E)"`,
    html: `<div style="left:30px;top:30px;width:220px;height:120px;background:linear-gradient(135deg,#0EA5E9,#6366F1 60%,#F43F5E)"></div>`,
  },
  {
    name: 'linear-transparent', bg: '#FFFFFF',
    up: `  rect a pos=abs x=20 y=30 w=240 h=50 fill="linear(90,#EF4444,transparent)"\n  rect b pos=abs x=20 y=100 w=240 h=50 fill="linear(90,#2563EB 20%,#2563EB00 80%)"`,
    html: `<div style="left:20px;top:30px;width:240px;height:50px;background:linear-gradient(90deg,#EF4444,transparent)"></div><div style="left:20px;top:100px;width:240px;height:50px;background:linear-gradient(90deg,#2563EB 20%,#2563EB00 80%)"></div>`,
  },
  {
    name: 'fade-to-blue', bg: '#FFFFFF',
    up: `  rect a pos=abs x=20 y=20 w=240 h=60 fill="linear(90,#FF0000,#0000FF00)"\n  rect b pos=abs x=20 y=100 w=240 h=60 fill="radial(at 50% 50%,#FF0000,#0000FF00)"`,
    html: `<div style="left:20px;top:20px;width:240px;height:60px;background:linear-gradient(90deg,#FF0000,#0000FF00)"></div><div style="left:20px;top:100px;width:240px;height:60px;background:radial-gradient(circle farthest-corner at 50% 50%,#FF0000,#0000FF00)"></div>`,
  },
  {
    name: 'radial', bg: '#FFFFFF',
    up: `  rect a pos=abs x=30 y=20 w=220 h=140 radius=20 fill="radial(at 30% 40%,#FDE68A,#F97316 50%,#7C2D12)"`,
    html: `<div style="left:30px;top:20px;width:220px;height:140px;border-radius:20px;background:radial-gradient(circle farthest-corner at 30% 40%,#FDE68A,#F97316 50%,#7C2D12)"></div>`,
  },
  {
    name: 'image-fits', bg: '#F1F5F9',
    up: `  rect a pos=abs x=16 y=30 w=70 h=120 radius=12 fill="image(cover.jpg,cover)"\n  rect b pos=abs x=100 y=30 w=80 h=120 fill="image(cover.jpg,contain)"\n  rect c pos=abs x=194 y=30 w=70 h=120 fill="image(cover.jpg,fill)"`,
    html: `<div style="left:16px;top:30px;width:70px;height:120px;border-radius:12px;background:url(cover.jpg) center/cover no-repeat"></div><div style="left:100px;top:30px;width:80px;height:120px;background:url(cover.jpg) center/contain no-repeat"></div><div style="left:194px;top:30px;width:70px;height:120px;background:url(cover.jpg) 0 0/100% 100% no-repeat"></div>`,
  },
  {
    name: 'strokes-align', bg: '#FFFFFF',
    up: `  rect a pos=abs x=20 y=50 w=70 h=70 radius=12 fill=#E0E7FF stroke=4,#0F172A,inside\n  rect b pos=abs x=105 y=50 w=70 h=70 radius=12 fill=#E0E7FF stroke=4,#0F172A,center\n  rect c pos=abs x=190 y=50 w=70 h=70 radius=12 fill=#E0E7FF stroke=4,#0F172A,outside\n  rect d pos=abs x=20 y=140 w=240 h=28 radius=8 fill=#FDE68A stroke=6,#2563EB80`,
    html: `<div style="left:20px;top:50px;width:70px;height:70px;border-radius:12px;background:#E0E7FF;border:4px solid #0F172A"></div><div style="left:105px;top:50px;width:70px;height:70px;border-radius:12px;background:#E0E7FF"></div><div style="left:103px;top:48px;width:74px;height:74px;border-radius:14px;border:4px solid #0F172A"></div><div style="left:190px;top:50px;width:70px;height:70px;border-radius:12px;background:#E0E7FF"></div><div style="left:186px;top:46px;width:78px;height:78px;border-radius:16px;border:4px solid #0F172A"></div><div style="left:20px;top:140px;width:240px;height:28px;border-radius:8px;background:#FDE68A;border:6px solid #2563EB80"></div>`,
  },
  {
    name: 'stroke-dash-sides', bg: '#FFFFFF',
    up: `  rect a pos=abs x=30 y=20 w=220 h=80 radius=12 fill=#EFF6FF stroke=2,#2563EB,center dash=6,4\n  rect b pos=abs x=30 y=120 w=100 h=44 fill=#F8FAFC stroke=2,#0F172A sides=bottom\n  rect c pos=abs x=150 y=120 w=100 h=44 fill=#F8FAFC stroke=3,#DC2626 sides=top,left`,
    html: `<div style="left:30px;top:20px;width:220px;height:80px;border-radius:12px;background:#EFF6FF"></div><svg style="left:30px;top:20px;overflow:visible" width="220" height="80"><rect x="0" y="0" width="220" height="80" rx="12" fill="none" stroke="#2563EB" stroke-width="2" stroke-dasharray="6 4"/></svg><div style="left:30px;top:120px;width:100px;height:44px;background:#F8FAFC;border-bottom:2px solid #0F172A"></div><div style="left:150px;top:120px;width:100px;height:44px;background:#F8FAFC;border-top:3px solid #DC2626;border-left:3px solid #DC2626"></div>`,
  },
  {
    name: 'drop-shadows', bg: '#F1F5F9',
    up: `  rect a pos=abs x=30 y=30 w=100 h=90 radius=16 fill=#FFFFFF shadow="0,12,24,-4,#0F172A40"\n  rect b pos=abs x=160 y=30 w=100 h=90 radius=16 fill=#FFFFFF shadow="0,1,2,#0000001A;0,8,24,6,#2563EB33"`,
    html: `<div style="left:30px;top:30px;width:100px;height:90px;border-radius:16px;background:#FFFFFF;box-shadow:0 12px 24px -4px #0F172A40"></div><div style="left:160px;top:30px;width:100px;height:90px;border-radius:16px;background:#FFFFFF;box-shadow:0 1px 2px #0000001A,0 8px 24px 6px #2563EB33"></div>`,
  },
  {
    name: 'hard-shadows', bg: '#FFFFFF',
    up: `  rect a pos=abs x=30 y=40 w=90 h=80 fill=#FDE68A stroke=2,#0F172A shadow="8,8,0,#0F172A"\n  rect b pos=abs x=160 y=40 w=90 h=80 radius=20 fill=#FFFFFF shadow="-6,6,0,4,#F43F5E80"`,
    html: `<div style="left:30px;top:40px;width:90px;height:80px;background:#FDE68A;border:2px solid #0F172A;box-shadow:8px 8px 0 #0F172A"></div><div style="left:160px;top:40px;width:90px;height:80px;border-radius:20px;background:#FFFFFF;box-shadow:-6px 6px 0 4px #F43F5E80"></div>`,
  },
  {
    name: 'inner-shadows', bg: '#FFFFFF',
    up: `  rect a pos=abs x=20 y=40 w=72 h=100 radius=20 fill=#E2E8F0 inner="0,4,8,#0F172A55"\n  rect b pos=abs x=104 y=40 w=72 h=100 radius=12 fill=#FFFFFF inner="0,0,0,3,#2563EB"\n  rect c pos=abs x=188 y=40 w=72 h=100 radius=full fill=#F5F3FF inner="0,-6,12,2,#7C3AED66"`,
    html: `<div style="left:20px;top:40px;width:72px;height:100px;border-radius:20px;background:#E2E8F0;box-shadow:inset 0 4px 8px #0F172A55"></div><div style="left:104px;top:40px;width:72px;height:100px;border-radius:12px;background:#FFFFFF;box-shadow:inset 0 0 0 3px #2563EB"></div><div style="left:188px;top:40px;width:72px;height:100px;border-radius:9999px;background:#F5F3FF;box-shadow:inset 0 -6px 12px 2px #7C3AED66"></div>`,
  },
  {
    name: 'layer-blur', bg: '#FFFFFF',
    up: `  rect a pos=abs x=40 y=50 w=120 h=80 radius=12 fill=#6366F1 blur=6\n  ellipse b pos=abs x=180 y=55 w=70 h=70 fill=#F43F5E blur=3`,
    html: `<div style="left:40px;top:50px;width:120px;height:80px;border-radius:12px;background:#6366F1;filter:blur(6px)"></div><div style="left:180px;top:55px;width:70px;height:70px;border-radius:50%;background:#F43F5E;filter:blur(3px)"></div>`,
  },
  {
    name: 'background-blur', bg: '#FFFFFF',
    up: `${stripeUp}\n  rect g pos=abs x=50 y=40 w=180 h=100 radius=16 fill=#FFFFFF66 bgblur=12`,
    html: `${stripeHtml}<div style="left:50px;top:40px;width:180px;height:100px;border-radius:16px;background:#FFFFFF66;backdrop-filter:blur(12px)"></div>`,
  },
  {
    name: 'blend-modes', bg: '#FFFFFF',
    up: `  rect bg pos=abs x=0 y=0 w=280 h=180 fill="linear(90,#22D3EE,#F472B6)"\n` +
      ['multiply', 'screen', 'overlay', 'difference', 'color-burn', 'luminosity'].map((m, i) => `  ellipse e${i} pos=abs x=${14 + (i % 3) * 88} y=${14 + Math.floor(i / 3) * 84} w=76 h=76 fill=#F59E0B blend=${m}`).join('\n'),
    html: `<div style="left:0;top:0;width:280px;height:180px;background:linear-gradient(90deg,#22D3EE,#F472B6)"></div>` +
      ['multiply', 'screen', 'overlay', 'difference', 'color-burn', 'luminosity'].map((m, i) => `<div style="left:${14 + (i % 3) * 88}px;top:${14 + Math.floor(i / 3) * 84}px;width:76px;height:76px;border-radius:50%;background:#F59E0B;mix-blend-mode:${m}"></div>`).join(''),
  },
  {
    name: 'group-opacity', bg: '#FFFFFF',
    up: `  stack g pos=abs x=40 y=30 w=200 h=120 opacity=0.5\n    rect a pos=abs x=0 y=0 w=120 h=120 fill=#2563EB\n    rect b pos=abs x=80 y=0 w=120 h=120 radius=60 fill=#DC2626`,
    html: `<div style="left:40px;top:30px;width:200px;height:120px;opacity:0.5"><div style="position:absolute;left:0;top:0;width:120px;height:120px;background:#2563EB"></div><div style="position:absolute;left:80px;top:0;width:120px;height:120px;border-radius:60px;background:#DC2626"></div></div>`,
  },
  {
    name: 'rotation', bg: '#FFFFFF',
    up: `  rect a pos=abs x=80 y=50 w=120 h=80 radius=12 fill="linear(90,#6366F1,#EC4899)" rotate=15 shadow="0,8,16,#0F172A40"`,
    html: `<div style="left:80px;top:50px;width:120px;height:80px;border-radius:12px;background:linear-gradient(90deg,#6366F1,#EC4899);transform:rotate(15deg);box-shadow:0 8px 16px #0F172A40"></div>`,
  },
  {
    name: 'rounded-clip', bg: '#FFFFFF',
    up: `  stack c pos=abs x=40 y=20 w=200 h=140 radius=24 clip=true fill=#E2E8F0\n    ellipse a pos=abs x=-40 y=-30 w=160 h=160 fill=#F59E0B\n    rect b pos=abs x=120 y=80 w=120 h=100 fill=#10B981`,
    html: `<div style="left:40px;top:20px;width:200px;height:140px;border-radius:24px;overflow:hidden;background:#E2E8F0"><div style="position:absolute;left:-40px;top:-30px;width:160px;height:160px;border-radius:50%;background:#F59E0B"></div><div style="position:absolute;left:120px;top:80px;width:120px;height:100px;background:#10B981"></div></div>`,
  },
  {
    name: 'shapes', bg: '#FFFFFF',
    up: `  ellipse a pos=abs x=14 y=20 w=80 h=50 fill=#FDE68A stroke=3,#B45309\n  polygon b pos=abs x=110 y=14 w=64 h=64 sides=6 fill=#6366F1\n  star c pos=abs x=192 y=14 w=70 h=66 points=5 inner=0.45 fill=#F59E0B\n  path d pos=abs x=20 y=100 w=60 h=60 d="M0 0 L24 12 L0 24 Z" fill=#10B981\n  line e pos=abs x=110 y=110 w=150 h=50 stroke=3,#0F172A cap=round`,
    html: `<div style="left:14px;top:20px;width:80px;height:50px;border-radius:50%;background:#FDE68A;border:3px solid #B45309"></div>` +
      `<svg style="left:110px;top:14px" width="64" height="64"><polygon points="${polyPoints(6, 64, 64, false)}" fill="#6366F1"/></svg>` +
      `<svg style="left:192px;top:14px" width="70" height="66"><polygon points="${polyPoints(5, 70, 66, true, 0.45)}" fill="#F59E0B"/></svg>` +
      `<svg style="left:20px;top:100px" width="60" height="60" viewBox="0 0 24 24" preserveAspectRatio="none"><path d="M0 0 L24 12 L0 24 Z" fill="#10B981"/></svg>` +
      `<svg style="left:110px;top:110px;overflow:visible" width="150" height="50"><line x1="0" y1="0" x2="150" y2="50" stroke="#0F172A" stroke-width="3" stroke-linecap="round"/></svg>`,
  },
  {
    name: 'text-shadow', bg: '#FFFFFF',
    up: `  text t pos=abs x=20 y=50 "Shadowed" size=44 weight=800 lh=56 color=#0F172A shadow="0,4,8,#2563EB99"`,
    html: `<div style="left:20px;top:50px;font:800 44px/56px UpInter;white-space:pre;color:#0F172A;text-shadow:0 4px 8px #2563EB99">Shadowed</div>`,
  },
  {
    name: 'text-decoration', bg: '#FFFFFF',
    up: [[12, 8, 18, 'underline'], [14, 28, 20, 'underline'], [20, 52, 28, 'underline'], [28, 84, 36, 'underline'], [40, 126, 50, 'underline']]
      .map(([s, y, lh], i) => `  text u${i} pos=abs x=12 y=${y} "Ilium arc" size=${s} lh=${lh} underline=true color=#1D4ED8\n  text k${i} pos=abs x=${150} y=${y} "Sum total" size=${s} lh=${lh} strike=true color=#52525B`).join('\n'),
    html: [[12, 8, 18], [14, 28, 20], [20, 52, 28], [28, 84, 36], [40, 126, 50]]
      .map(([s, y, lh]) => `<div style="left:12px;top:${y}px;font:400 ${s}px/${lh}px UpInter;white-space:pre;color:#1D4ED8;text-decoration:underline">Ilium arc</div><div style="left:150px;top:${y}px;font:400 ${s}px/${lh}px UpInter;white-space:pre;color:#52525B;text-decoration:line-through">Sum total</div>`).join(''),
  },
  {
    name: 'charts', bg: '#FFFFFF', html: null,
    up: `  chart a pos=abs x=10 y=10 w=170 h=70 kind=area data="12,18,14,22,19,28,24,31"\n  chart b pos=abs x=10 y=96 w=170 h=74 kind=bar data="4,7,5,9,6,3,8" highlight=3\n  chart c pos=abs x=192 y=10 w=80 h=80 kind=donut data="42,28,18,12" thickness=14\n  chart d pos=abs x=192 y=110 w=80 h=50 kind=line data="3,5,4,8,6,9" dots=true grid=3`,
  },
];

function htmlDoc(c) {
  return `<!doctype html><html><head><meta charset="utf-8"><style>@font-face{font-family:UpInter;src:url("${fontUrl}") format("truetype");font-weight:100 900}*{box-sizing:border-box;margin:0;padding:0}html,body{background:#fff}#r{position:relative;width:280px;height:180px;background:${c.bg};overflow:hidden}#r>*{position:absolute}</style></head><body><div id="r">${c.html}</div></body></html>`;
}

const compareJs = async ({ a, b, w, h, labels }) => {
  const load = src => new Promise((ok, bad) => { const i = new Image(); i.onload = () => ok(i); i.onerror = bad; i.src = src; });
  const data = async src => {
    const i = await load(src);
    const c = document.createElement('canvas'); c.width = w; c.height = h;
    const x = c.getContext('2d'); x.drawImage(i, 0, 0);
    return { img: i, px: x.getImageData(0, 0, w, h).data };
  };
  const A = await data(a), B = await data(b);
  let over0 = 0, over8 = 0, over32 = 0, max = 0, sum = 0;
  const diff = new ImageData(w, h);
  for (let i = 0; i < w * h; i++) {
    let d = 0;
    for (let k = 0; k < 3; k++) d = Math.max(d, Math.abs(A.px[i * 4 + k] - B.px[i * 4 + k]));
    sum += d; if (d > 0) over0++; if (d > 8) over8++; if (d > 32) over32++; if (d > max) max = d;
    const v = Math.min(255, d * 4);
    diff.data[i * 4] = 255; diff.data[i * 4 + 1] = 255 - v; diff.data[i * 4 + 2] = 255 - v; diff.data[i * 4 + 3] = 255;
  }
  const s = 2, pad = 12, top = 22;
  const c = document.createElement('canvas'); c.width = 3 * w * s + 4 * pad; c.height = h * s + top + pad;
  const x = c.getContext('2d');
  x.fillStyle = '#E5E7EB'; x.fillRect(0, 0, c.width, c.height);
  x.imageSmoothingEnabled = false;
  const dc = document.createElement('canvas'); dc.width = w; dc.height = h; dc.getContext('2d').putImageData(diff, 0, 0);
  [A.img, B.img, dc].forEach((im, i) => x.drawImage(im, pad + i * (w * s + pad), top, w * s, h * s));
  x.fillStyle = '#111827'; x.font = '600 13px sans-serif';
  labels.forEach((t, i) => x.fillText(t, pad + i * (w * s + pad), 16));
  const n = w * h;
  return { png: c.toDataURL('image/png'), over0: over0 / n, over8: over8 / n, over32: over32 / n, max, mean: sum / n };
};

mkdirSync(outDir, { recursive: true });
const work = mkdtempSync(join(tmpdir(), 'underpaint-fx-'));
copyFileSync(image, join(work, 'cover.jpg'));
const browser = await chromium.launch({ headless: true, args: process.platform === 'linux' ? ['--font-render-hinting=none'] : [] });
const page = await browser.newPage({ deviceScaleFactor: 1, viewport: { width: 280, height: 180 } });
const tool = await browser.newPage({ deviceScaleFactor: 1, viewport: { width: 1800, height: 500 } });
await tool.goto('file://' + join(work, 'cover.jpg'));
const rows = [];
const pct = v => (100 * v).toFixed(2) + '%';
try {
  for (const c of cases) {
    if (only.length && !only.includes(c.name)) continue;
    const up = join(work, `${c.name}.up`);
    writeFileSync(up, `screen Fx w=280 h=180 fill=${c.bg}\n${c.up}\n`);
    const png = join(work, `${c.name}.core.png`);
    const svg = join(work, `${c.name}.core.svg`);
    const res = execFileSync(bin, ['render', up, '-o', png, '--scale', '1'], { stdio: ['ignore', 'pipe', 'pipe'] }).toString();
    execFileSync(bin, ['render', up, '-o', svg], { stdio: ['ignore', 'pipe', 'pipe'] });
    const corePng = 'data:image/png;base64,' + readFileSync(png).toString('base64');
    await page.goto('file://' + svg);
    const svgShot = 'data:image/png;base64,' + (await page.screenshot({ clip: { x: 0, y: 0, width: 280, height: 180 } })).toString('base64');
    const row = { name: c.name };
    if (c.html) {
      const hp = join(work, `${c.name}.html`);
      writeFileSync(hp, htmlDoc(c));
      await page.goto('file://' + hp);
      await page.evaluate(() => document.fonts.ready);
      const chrome = 'data:image/png;base64,' + (await page.screenshot({ clip: { x: 0, y: 0, width: 280, height: 180 } })).toString('base64');
      const r = await tool.evaluate(compareJs, { a: corePng, b: chrome, w: 280, h: 180, labels: ['underpaint PNG', 'Chromium (CSS)', 'difference x4'] });
      writeFileSync(join(outDir, `${c.name}.png`), Buffer.from(r.png.split(',')[1], 'base64'));
      Object.assign(row, { css_over8: r.over8, css_over32: r.over32, css_any: r.over0, css_max: r.max, css_mean: +r.mean.toFixed(3) });
    }
    const s = await tool.evaluate(compareJs, { a: corePng, b: svgShot, w: 280, h: 180, labels: ['underpaint PNG', 'underpaint SVG in Chromium', 'difference x4'] });
    writeFileSync(join(outDir, `${c.name}.svg-parity.png`), Buffer.from(s.png.split(',')[1], 'base64'));
    Object.assign(row, { svg_over8: s.over8, svg_over32: s.over32, svg_max: s.max });
    rows.push(row);
    console.log(`${c.name.padEnd(20)} css >8: ${row.css_over8 === undefined ? '   -   ' : pct(row.css_over8).padStart(7)} >32: ${row.css_over32 === undefined ? '   -   ' : pct(row.css_over32).padStart(7)} max ${String(row.css_max ?? '-').padStart(3)}   svg >8: ${pct(row.svg_over8).padStart(7)} >32: ${pct(row.svg_over32).padStart(7)} max ${String(row.svg_max).padStart(3)}`);
    if (/warning|error/i.test(res)) console.log('    ' + res.trim().split('\n').join('\n    '));
  }
} finally {
  await browser.close();
}
writeFileSync(join(outDir, 'summary.json'), JSON.stringify(rows, null, 1));
