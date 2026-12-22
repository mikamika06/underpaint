import type { RNode, RenderTree, Paint, Stroke, Effect, GlyphRun } from '../state/types';
import { keyOf, parentKeyOf, normalizeTree } from '../state/tree';
import { rrectPath, type Mat, type R, mul, applyVec, scaleOf, boundsOf, intersects, inflate, intersect, union, rrect, clampRadii } from './geom';
import type { GlyphCache } from './glyphs';
import type { ImageCache } from './images';

export type Ctx = CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D;
type Surface = HTMLCanvasElement | OffscreenCanvas;
type ShadowFx = { t: 'drop' | 'inner'; x: number; y: number; blur: number; spread: number; c: string };

export interface DrawOpts {
  hidden?: Set<string> | null;
  anim?: Map<string, { a: number; dy: number }> | null;
  animKids?: Map<string, { a: number; dy: number }> | null;
  view?: R | null;
}

export interface TreeIndex {
  kids: Map<string, RNode[]>;
  byKey: Map<string, RNode>;
  roots: RNode[];
  vb: Map<RNode, R>;
}

const SHAPE_KINDS = new Set(['ellipse', 'polygon', 'star', 'path', 'line']);
const indexCache = new WeakMap<RenderTree, TreeIndex>();

export { parentKeyOf };

export function effectExtent(n: RNode): number {
  let e = 0;
  for (const f of n.effects) {
    if (f.t === 'drop') e = Math.max(e, Math.abs(f.x) + Math.abs(f.y) + Math.max(0, f.spread) + f.blur * 1.5 + 1);
    else if (f.t === 'blur') e = Math.max(e, f.r * 3 + 1);
  }
  for (const s of n.strokes) if (s.align !== 'inside') e = Math.max(e, s.w + 1);
  if (n.shape) for (const p of n.shape.paths) if (p.stroke) e = Math.max(e, p.sw / 2 + 1);
  return e;
}

export function indexTree(t: RenderTree): TreeIndex {
  let ix = indexCache.get(t);
  if (ix) return ix;
  if (t.nodes.length && t.nodes[0].pk === undefined) normalizeTree(t);
  const kids = new Map<string, RNode[]>();
  const byKey = new Map<string, RNode>();
  for (const n of t.nodes) {
    byKey.set(keyOf(n), n);
    const p = parentKeyOf(n);
    if (p == null) continue;
    let arr = kids.get(p);
    if (!arr) kids.set(p, (arr = []));
    arr.push(n);
  }
  const roots = t.frames.map((id) => byKey.get(`${id}`)).filter((n): n is RNode => !!n);
  for (const n of t.nodes) if (parentKeyOf(n) == null && !roots.includes(n)) roots.push(n);
  const vb = new Map<RNode, R>();
  for (let i = t.nodes.length - 1; i >= 0; i--) {
    const n = t.nodes[i];
    const own = inflate(boundsOf(n.m, 0, 0, n.w, n.h), effectExtent(n));
    let r: R = own;
    const ks = kids.get(keyOf(n));
    if (ks) {
      let cu: R | null = null;
      for (const k of ks) {
        const kv = vb.get(k);
        if (kv) cu = union(cu, kv);
      }
      if (cu) {
        if (n.clip) {
          const c = intersect(cu, boundsOf(n.m, 0, 0, n.w, n.h));
          if (c) r = union(r, c);
        } else r = union(r, cu);
      }
    }
    vb.set(n, r);
  }
  ix = { kids, byKey, roots, vb };
  indexCache.set(t, ix);
  return ix;
}

function makeSurface(w: number, h: number): Surface {
  if (typeof OffscreenCanvas !== 'undefined') return new OffscreenCanvas(w, h);
  const c = document.createElement('canvas');
  c.width = w;
  c.height = h;
  return c;
}

class Pool {
  private free: Surface[] = [];
  get(w: number, h: number): { s: Surface; ctx: Ctx } {
    let s = this.free.pop();
    if (!s) s = makeSurface(w, h);
    if (s.width < w || s.height < h || s.width > w * 2 + 256 || s.height > h * 2 + 256) {
      s.width = w;
      s.height = h;
    }
    const ctx = s.getContext('2d') as Ctx;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.globalAlpha = 1;
    ctx.globalCompositeOperation = 'source-over';
    ctx.filter = 'none';
    ctx.clearRect(0, 0, w, h);
    return { s, ctx };
  }
  put(s: Surface): void {
    if (this.free.length < 6) this.free.push(s);
  }
}

let filterOk: boolean | null = null;
function supportsFilter(ctx: Ctx): boolean {
  if (filterOk == null) {
    const prev = ctx.filter;
    ctx.filter = 'blur(1px)';
    filterOk = ctx.filter === 'blur(1px)';
    ctx.filter = prev;
  }
  return filterOk;
}

function setM(ctx: Ctx, m: Mat): void {
  ctx.setTransform(m[0], m[1], m[2], m[3], m[4], m[5]);
}

export class Renderer {
  private pool = new Pool();
  private shapeCache = new WeakMap<object, Path2D>();
  constructor(public glyphs: GlyphCache, public images: ImageCache) {}

  drawRoots(ctx: Ctx, tree: RenderTree, roots: RNode[], base: Mat, opts: DrawOpts = {}): void {
    const ix = indexTree(tree);
    for (const r of roots) this.drawNode(ctx, ix, r, base, opts, 1);
  }

  drawNodeTree(ctx: Ctx, tree: RenderTree, n: RNode, base: Mat, opts: DrawOpts = {}): void {
    this.drawNode(ctx, indexTree(tree), n, base, opts, 1);
  }

  private drawNode(ctx: Ctx, ix: TreeIndex, n: RNode, base: Mat, opts: DrawOpts, depth: number): void {
    if (!n.visible) return;
    const k = keyOf(n);
    if (opts.hidden && opts.hidden.has(k)) return;
    const alpha = n.opacity;
    let b = base;
    const an = opts.anim?.get(k);
    if (an) {
      if (an.a <= 0.001) return;
      if (an.dy) b = mul(base, [1, 0, 0, 1, 0, an.dy]);
      const ga = ctx.globalAlpha;
      ctx.globalAlpha = ga * an.a;
      this.drawNode(ctx, ix, n, b, { ...opts, anim: null, animKids: opts.anim }, depth);
      ctx.globalAlpha = ga;
      return;
    }
    if (opts.animKids) opts = { ...opts, anim: opts.animKids, animKids: null };
    if (alpha <= 0.001) return;
    const vb = ix.vb.get(n);
    if (opts.view && vb) {
      const dv = boundsOf(b, vb.x, vb.y, vb.w, vb.h);
      if (!intersects(dv, opts.view)) return;
    }
    const kids = ix.kids.get(k);
    const layerBlur = n.effects.find((e) => e.t === 'blur') as { t: 'blur'; r: number } | undefined;
    const simple = !kids && n.strokes.length === 0 && n.fills.length <= 1 && !n.text && !n.shape && n.effects.length === 0;
    const needsLayer = (alpha < 0.999 && !simple) || (n.blend && n.blend !== 'normal' && n.blend !== 'pass') || (!!layerBlur && layerBlur.r > 0);
    if (!needsLayer) {
      if (alpha < 0.999) {
        const ga = ctx.globalAlpha;
        ctx.globalAlpha = ga * alpha;
        this.content(ctx, ix, n, b, opts, kids, depth);
        ctx.globalAlpha = ga;
      } else this.content(ctx, ix, n, b, opts, kids, depth);
      return;
    }
    const cw = ctx.canvas.width, ch = ctx.canvas.height;
    const sc = scaleOf(b);
    const sigma = layerBlur ? layerBlur.r * sc : 0;
    const area = vb ?? boundsOf(n.m, 0, 0, n.w, n.h);
    let dr = boundsOf(b, area.x, area.y, area.w, area.h);
    const screen = inflate({ x: 0, y: 0, w: cw, h: ch }, sigma * 3);
    const cut = intersect(inflate(dr, 1), screen);
    if (!cut) return;
    dr = { x: Math.floor(cut.x), y: Math.floor(cut.y), w: Math.ceil(cut.x + cut.w) - Math.floor(cut.x), h: Math.ceil(cut.y + cut.h) - Math.floor(cut.y) };
    if (dr.w <= 0 || dr.h <= 0 || dr.w * dr.h > 64e6) return;
    const { s, ctx: lc } = this.pool.get(dr.w, dr.h);
    const lb: Mat = [b[0], b[1], b[2], b[3], b[4] - dr.x, b[5] - dr.y];
    this.content(lc, ix, n, lb, { ...opts, view: opts.view ? { x: opts.view.x - dr.x, y: opts.view.y - dr.y, w: opts.view.w, h: opts.view.h } : null }, kids, depth);
    ctx.save();
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.globalAlpha = ctx.globalAlpha * alpha;
    if (n.blend && n.blend !== 'normal' && n.blend !== 'pass') ctx.globalCompositeOperation = n.blend as GlobalCompositeOperation;
    if (sigma > 0 && supportsFilter(ctx)) ctx.filter = `blur(${sigma}px)`;
    ctx.drawImage(s, 0, 0, dr.w, dr.h, dr.x, dr.y, dr.w, dr.h);
    ctx.restore();
    this.pool.put(s);
  }

  geometry(n: RNode): Path2D {
    let p = this.shapeCache.get(n);
    if (p) return p;
    p = new Path2D();
    if (n.shape && SHAPE_KINDS.has(n.kind)) {
      for (const sp of n.shape.paths) p.addPath(new Path2D(sp.d));
    } else rrect(p, 0, 0, n.w, n.h, n.radius);
    this.shapeCache.set(n, p);
    return p;
  }

  private shapePath(sp: { d: string }): Path2D {
    let p = this.shapeCache.get(sp);
    if (!p) {
      p = new Path2D(sp.d);
      this.shapeCache.set(sp, p);
    }
    return p;
  }

  private content(ctx: Ctx, ix: TreeIndex, n: RNode, base: Mat, opts: DrawOpts, kids: RNode[] | undefined, depth: number): void {
    const M = mul(base, n.m);
    const isShape = !!n.shape && SHAPE_KINDS.has(n.kind);
    const geom = n.w > 0 && n.h > 0 || isShape ? this.geometry(n) : null;
    const drops: Effect[] = [];
    const inners: Effect[] = [];
    let bg = 0;
    for (const e of n.effects) {
      if (e.t === 'drop') drops.push(e);
      else if (e.t === 'inner') inners.push(e);
      else if (e.t === 'bgblur') bg = e.r;
    }
    if (drops.length) {
      const sg = n.kind === 'text' && n.fills.length === 0 && n.text ? this.textGeometry(n) : geom;
      if (sg) for (let i = drops.length - 1; i >= 0; i--) this.dropShadow(ctx, M, n, sg, drops[i] as ShadowFx, !isShape && n.kind !== 'text');
    }
    if (bg > 0 && geom) this.backdropBlur(ctx, M, n, geom, bg);
    if (geom) for (let i = n.fills.length - 1; i >= 0; i--) this.fillPaint(ctx, M, n, geom, n.fills[i]);
    if (n.image) this.imageNode(ctx, M, n);
    if (inners.length && geom) for (let i = inners.length - 1; i >= 0; i--) this.innerShadow(ctx, M, n, geom, inners[i] as ShadowFx);
    if (n.shape) this.shapes(ctx, M, n);
    if (n.text) this.text(ctx, M, n);
    if (kids) {
      if (n.clip) {
        ctx.save();
        setM(ctx, M);
        const cp = new Path2D();
        rrect(cp, 0, 0, n.w, n.h, n.radius);
        ctx.clip(cp);
        for (const c of kids) this.drawNode(ctx, ix, c, base, opts, depth + 1);
        ctx.restore();
      } else for (const c of kids) this.drawNode(ctx, ix, c, base, opts, depth + 1);
    }
    if (n.strokes.length) for (let i = n.strokes.length - 1; i >= 0; i--) this.stroke(ctx, M, n, n.strokes[i], isShape ? geom : null);
  }

  private textGeometry(n: RNode): Path2D {
    const p = new Path2D();
    for (const r of n.text!.runs) p.addPath(this.glyphs.run(r));
    return p;
  }

  style(ctx: Ctx, p: Paint, w: number, h: number): string | CanvasGradient | null {
    switch (p.t) {
      case 'solid':
        return p.c;
      case 'linear': {
        const rad = (p.angle * Math.PI) / 180;
        const dx = Math.sin(rad), dy = -Math.cos(rad);
        const half = (w * Math.abs(dx) + h * Math.abs(dy)) / 2;
        const cx = w / 2, cy = h / 2;
        const g = ctx.createLinearGradient(cx - dx * half, cy - dy * half, cx + dx * half, cy + dy * half);
        for (const [o, c] of p.stops) g.addColorStop(Math.min(1, Math.max(0, o)), c);
        return g;
      }
      case 'radial': {
        const cx = p.cx * w, cy = p.cy * h;
        const r = Math.max(Math.hypot(cx, cy), Math.hypot(w - cx, cy), Math.hypot(cx, h - cy), Math.hypot(w - cx, h - cy));
        const g = ctx.createRadialGradient(cx, cy, 0, cx, cy, Math.max(r, 1e-3));
        for (const [o, c] of p.stops) g.addColorStop(Math.min(1, Math.max(0, o)), c);
        return g;
      }
      default:
        return null;
    }
  }

  private fillPaint(ctx: Ctx, M: Mat, n: RNode, geom: Path2D, p: Paint): void {
    setM(ctx, M);
    if (p.t === 'image') {
      ctx.save();
      ctx.clip(geom);
      this.drawFit(ctx, p.src, p.fit, n.w, n.h, false);
      ctx.restore();
      return;
    }
    const st = this.style(ctx, p, n.w, n.h);
    if (!st) return;
    ctx.fillStyle = st;
    ctx.fill(geom);
  }

  private drawFit(ctx: Ctx, src: string, fit: string, w: number, h: number, placeholder: boolean): boolean {
    const e = this.images.get(src);
    if (e.state !== 'ok' || !e.img || !e.w || !e.h) {
      if (placeholder) {
        ctx.fillStyle = '#E5E7EB';
        ctx.fillRect(0, 0, w, h);
        if (e.state === 'error') {
          ctx.strokeStyle = '#9CA3AF';
          ctx.lineWidth = 1;
          ctx.beginPath();
          ctx.moveTo(0, 0);
          ctx.lineTo(w, h);
          ctx.moveTo(w, 0);
          ctx.lineTo(0, h);
          ctx.stroke();
        }
      }
      return false;
    }
    let sx = w / e.w, sy = h / e.h;
    if (fit === 'cover') sx = sy = Math.max(sx, sy);
    else if (fit === 'contain') sx = sy = Math.min(sx, sy);
    const dw = e.w * sx, dh = e.h * sy;
    ctx.imageSmoothingEnabled = true;
    ctx.imageSmoothingQuality = 'high';
    ctx.drawImage(e.img, (w - dw) / 2, (h - dh) / 2, dw, dh);
    return true;
  }

  private imageNode(ctx: Ctx, M: Mat, n: RNode): void {
    const im = n.image!;
    setM(ctx, M);
    ctx.save();
    const p = new Path2D();
    rrect(p, 0, 0, n.w, n.h, n.radius);
    ctx.clip(p);
    this.drawFit(ctx, im.src, im.fit, n.w, n.h, true);
    ctx.restore();
  }

  private shadowShift(ctx: Ctx, M: Mat, w: number, h: number, blurDev: number): number {
    const b = boundsOf(M, 0, 0, w, h);
    return Math.ceil(Math.max(0, ctx.canvas.width - b.x) + blurDev * 3 + Math.abs(b.w) + 64);
  }

  private dropShadow(ctx: Ctx, M: Mat, n: RNode, geom: Path2D, s: ShadowFx, boxy: boolean): void {
    const sc = scaleOf(M);
    const sp = s.spread || 0;
    let shape = geom;
    if (boxy && sp !== 0) {
      shape = new Path2D();
      const r = n.radius.map((v) => (v > 0 ? Math.max(0, v + sp) : v)) as [number, number, number, number];
      rrect(shape, -sp, -sp, n.w + 2 * sp, n.h + 2 * sp, r);
    }
    const [dx, dy] = applyVec(M, s.x, s.y);
    ctx.save();
    if (s.blur <= 0) {
      setM(ctx, mul([1, 0, 0, 1, dx, dy], M));
      ctx.fillStyle = s.c;
      ctx.fill(shape);
      if (!boxy && sp > 0) {
        ctx.lineWidth = sp * 2;
        ctx.strokeStyle = s.c;
        ctx.stroke(shape);
      }
      ctx.restore();
      return;
    }
    const blurDev = s.blur * sc;
    const shift = this.shadowShift(ctx, M, n.w + 2 * Math.abs(sp), n.h + 2 * Math.abs(sp), blurDev);
    setM(ctx, [M[0], M[1], M[2], M[3], M[4] + shift, M[5]]);
    ctx.shadowColor = s.c;
    ctx.shadowBlur = blurDev;
    ctx.shadowOffsetX = dx - shift;
    ctx.shadowOffsetY = dy;
    ctx.fillStyle = '#000';
    ctx.fill(shape);
    if (!boxy && sp > 0) {
      ctx.lineWidth = sp * 2;
      ctx.strokeStyle = '#000';
      ctx.stroke(shape);
    }
    ctx.restore();
  }

  private innerShadow(ctx: Ctx, M: Mat, n: RNode, geom: Path2D, s: ShadowFx): void {
    const sc = scaleOf(M);
    const sp = s.spread || 0;
    const pad = Math.abs(s.x) + Math.abs(s.y) + s.blur * 2 + Math.abs(sp) + 4;
    const hole = new Path2D();
    hole.rect(-pad, -pad, n.w + pad * 2, n.h + pad * 2);
    if (SHAPE_KINDS.has(n.kind) || sp === 0) hole.addPath(geom);
    else {
      const r = n.radius.map((v) => Math.max(0, v - sp)) as [number, number, number, number];
      rrect(hole, sp, sp, n.w - 2 * sp, n.h - 2 * sp, r);
    }
    const [dx, dy] = applyVec(M, s.x, s.y);
    ctx.save();
    setM(ctx, M);
    ctx.clip(geom);
    const blurDev = s.blur * sc;
    const shift = this.shadowShift(ctx, M, n.w + pad * 2, n.h + pad * 2, blurDev);
    setM(ctx, [M[0], M[1], M[2], M[3], M[4] + shift, M[5]]);
    ctx.shadowColor = s.c;
    ctx.shadowBlur = blurDev;
    ctx.shadowOffsetX = dx - shift;
    ctx.shadowOffsetY = dy;
    ctx.fillStyle = '#000';
    ctx.fill(hole, 'evenodd');
    ctx.restore();
  }

  private backdropBlur(ctx: Ctx, M: Mat, n: RNode, geom: Path2D, r: number): void {
    if (!supportsFilter(ctx)) return;
    const sc = scaleOf(M);
    const sigma = (r / 2) * sc;
    const cw = ctx.canvas.width, ch = ctx.canvas.height;
    const b = boundsOf(M, 0, 0, n.w, n.h);
    const src = intersect(inflate(b, sigma * 3), { x: 0, y: 0, w: cw, h: ch });
    if (!src) return;
    const x = Math.floor(src.x), y = Math.floor(src.y);
    const w = Math.ceil(src.x + src.w) - x, h = Math.ceil(src.y + src.h) - y;
    const { s, ctx: tc } = this.pool.get(w, h);
    tc.filter = `blur(${sigma}px)`;
    tc.drawImage(ctx.canvas, x, y, w, h, 0, 0, w, h);
    tc.filter = 'none';
    ctx.save();
    setM(ctx, M);
    ctx.clip(geom);
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.drawImage(s, 0, 0, w, h, x, y, w, h);
    ctx.restore();
    this.pool.put(s);
  }

  private shapes(ctx: Ctx, M: Mat, n: RNode): void {
    setM(ctx, M);
    const missing = !!n.shape!.missing;
    for (const sp of n.shape!.paths) {
      const p = missing ? rrectPath(0, 0, n.w, n.h, [2, 2, 2, 2]) : this.shapePath(sp);
      if (sp.fill) {
        const st = this.style(ctx, sp.fill, n.w, n.h);
        if (st) {
          ctx.fillStyle = st;
          ctx.fill(p);
        }
      }
      if (sp.stroke && sp.sw > 0) {
        const st = this.style(ctx, sp.stroke, n.w, n.h);
        if (st) {
          ctx.strokeStyle = st;
          ctx.lineWidth = sp.sw;
          ctx.lineCap = sp.cap ?? 'butt';
          ctx.lineJoin = sp.join ?? 'miter';
          ctx.setLineDash(missing ? [3, 2] : sp.dash ?? []);
          ctx.stroke(p);
          if (missing) ctx.setLineDash([]);
        }
      }
    }
  }

  private text(ctx: Ctx, M: Mat, n: RNode): void {
    setM(ctx, M);
    const t = n.text!;
    for (const r of t.runs) {
      if (!r.glyphs.length) continue;
      ctx.fillStyle = r.c;
      ctx.fill(this.glyphs.run(r as GlyphRun));
    }
    for (const d of t.deco) {
      ctx.fillStyle = d.c;
      ctx.fillRect(d.x, d.y, d.w, d.h);
    }
  }

  private stroke(ctx: Ctx, M: Mat, n: RNode, s: Stroke, shapeGeom: Path2D | null): void {
    if (s.w <= 0) return;
    const st = this.style(ctx, s.paint, n.w, n.h);
    if (!st) return;
    ctx.save();
    setM(ctx, M);
    ctx.strokeStyle = st;
    ctx.setLineDash(s.dash && s.dash.length ? s.dash : []);
    ctx.lineCap = s.cap ?? 'butt';
    ctx.lineJoin = s.join ?? 'miter';
    const sw = s.w;
    const sides = (s.sides || 'all').split(',').map((x) => x.trim()).filter(Boolean);
    if (shapeGeom) {
      if (s.align === 'center') {
        ctx.lineWidth = sw;
        ctx.stroke(shapeGeom);
      } else if (s.align === 'inside') {
        ctx.clip(shapeGeom);
        ctx.lineWidth = sw * 2;
        ctx.stroke(shapeGeom);
      } else {
        const out = new Path2D();
        out.rect(-sw * 2 - 1, -sw * 2 - 1, n.w + sw * 4 + 2, n.h + sw * 4 + 2);
        out.addPath(shapeGeom);
        ctx.clip(out, 'evenodd');
        ctx.lineWidth = sw * 2;
        ctx.stroke(shapeGeom);
      }
      ctx.restore();
      return;
    }
    const off = s.align === 'inside' ? sw / 2 : s.align === 'outside' ? -sw / 2 : 0;
    if (sides.length === 0 || sides.includes('all')) {
      const p = new Path2D();
      const radii = n.radius.map((v) => (v > 0 ? Math.max(0, v - off) : v)) as [number, number, number, number];
      rrect(p, off, off, n.w - 2 * off, n.h - 2 * off, radii);
      ctx.lineWidth = sw;
      ctx.stroke(p);
      ctx.restore();
      return;
    }
    if (s.align === 'inside') {
      const cp = new Path2D();
      rrect(cp, 0, 0, n.w, n.h, n.radius);
      ctx.clip(cp);
    }
    ctx.lineWidth = sw;
    const ext = s.align === 'outside' ? sw : 0;
    const p = new Path2D();
    for (const side of sides) {
      if (side === 'top') {
        p.moveTo(-ext, off);
        p.lineTo(n.w + ext, off);
      } else if (side === 'bottom') {
        p.moveTo(-ext, n.h - off);
        p.lineTo(n.w + ext, n.h - off);
      } else if (side === 'left') {
        p.moveTo(off, -ext);
        p.lineTo(off, n.h + ext);
      } else if (side === 'right') {
        p.moveTo(n.w - off, -ext);
        p.lineTo(n.w - off, n.h + ext);
      }
    }
    ctx.stroke(p);
    ctx.restore();
  }
}

export function visualBounds(tree: RenderTree, n: RNode): R {
  return indexTree(tree).vb.get(n) ?? boundsOf(n.m, 0, 0, n.w, n.h);
}

export { clampRadii };
