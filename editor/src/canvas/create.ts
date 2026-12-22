import { store, nodeRect, type Point } from '../state/store';
import type { RNode, Op } from '../state/types';
import type { CanvasView } from './view';
import type { Interaction } from './interact';
import { hitDeepest, chainOf } from './hit';
import { apply, invert, type Mat } from './geom';
import { BLUE, pill, fmtNum, UI_FONT } from './overlay';

type Anchor = { x: number; y: number; hx: number; hy: number; smooth: boolean };

const CONTAINER_KINDS = new Set(['screen', 'frame', 'row', 'col', 'grid', 'stack', 'free', 'component']);

export const FRAME_PRESETS: { name: string; w: number; h: number; group: string }[] = [
  { name: 'iPhone 16', w: 393, h: 852, group: 'Phone' },
  { name: 'iPhone 16 Pro Max', w: 430, h: 932, group: 'Phone' },
  { name: 'iPhone SE', w: 375, h: 667, group: 'Phone' },
  { name: 'Android', w: 412, h: 915, group: 'Phone' },
  { name: 'iPad', w: 820, h: 1180, group: 'Tablet' },
  { name: 'Laptop', w: 1280, h: 832, group: 'Desktop' },
  { name: 'Desktop', w: 1440, h: 1024, group: 'Desktop' },
];

export function quoteIfNeeded(v: string): string {
  return /^[^\s"=]+$/.test(v) && v !== '' ? v : `"${v.replace(/\\/g, '\\\\').replace(/"/g, '\\"')}"`;
}

export function idsOf(): Set<number> {
  const t = store.tree.value;
  return new Set(t ? t.nodes.filter((n) => !n.sub).map((n) => n.id) : []);
}

export function newIds(before: Set<number>): number[] {
  const t = store.tree.value;
  if (!t) return [];
  const out: number[] = [];
  for (const n of t.nodes) if (!n.sub && !before.has(n.id)) out.push(n.id);
  return out;
}

export function uniqueName(base: string): string {
  const t = store.tree.value;
  const names = new Set((t?.nodes ?? []).map((n) => n.name));
  let i = 1;
  while (names.has(`${base}${i}`)) i++;
  return `${base}${i}`;
}

export function containerAt(p: Point): RNode | null {
  const tree = store.tree.value;
  if (!tree) return null;
  const deep = hitDeepest(tree, p, 0);
  if (!deep) return null;
  for (const c of chainOf(tree, deep)) {
    if (c.sub || c.instance) continue;
    if (CONTAINER_KINDS.has(c.kind) || (c.layout && c.kind !== 'text')) return c;
  }
  return null;
}

export function insertIndexAt(cont: RNode, p: Point): number {
  const dir = cont.layout?.dir;
  if (!dir || dir === 'none' || dir === 'free') return -1;
  const sibs = store.childrenOf(cont).filter((s) => s.visible);
  let i = 0;
  for (const s of sibs) {
    const r = nodeRect(s);
    if (dir === 'row' ? p.x > r.x + r.w / 2 : p.y > r.y + r.h / 2) i++;
  }
  return i;
}

export function insertAt(p: Point, kind: string, name: string | null, content: string | null, props: [string, string | number][], size: { w: number; h: number } | null, opts: { center?: boolean } = {}): number[] {
  const cont = containerAt(p);
  const auto = !!cont && !!cont.layout && cont.layout.dir !== 'none' && cont.layout.dir !== 'free';
  const parts: string[] = [kind];
  if (name) parts.push(name);
  if (content != null) parts.push(`"${content.replace(/\\/g, '\\\\').replace(/"/g, '\\"').replace(/\n/g, '\\n')}"`);
  const pos: [string, string | number][] = [];
  const dims: [string, string | number][] = [];
  if (size) {
    dims.push(['w', fmtNum(size.w)]);
    dims.push(['h', fmtNum(size.h)]);
  }
  let index = -1;
  if (!auto) {
    let lx = p.x, ly = p.y;
    if (opts.center && size) {
      lx -= size.w / 2;
      ly -= size.h / 2;
    }
    if (cont) {
      const inv = invert(cont.m as Mat);
      [lx, ly] = apply(inv, lx, ly);
    }
    pos.push(['x', fmtNum(Math.round(lx))]);
    pos.push(['y', fmtNum(Math.round(ly))]);
  } else index = insertIndexAt(cont!, p);
  const all: [string, string | number][] = kind === 'screen' ? [...dims, ...pos, ...props] : [...pos, ...dims, ...props];
  for (const [k, v] of all) parts.push(`${k}=${quoteIfNeeded(String(v))}`);
  const source = parts.join(' ');
  const parent = cont ? cont.id : store.page.value ?? 0;
  const before = idsOf();
  const res = store.apply([{ op: 'insert', parent, index, source } as Op]);
  if (!res.ok && !res.changed.length) return [];
  const ids = res.inserted?.length ? res.inserted : newIds(before);
  const top = ids.filter((id) => {
    const n = store.rnode({ id });
    return n && !ids.includes(store.parentOf(n)?.id ?? -1);
  });
  if (top.length) store.select(top.map((id) => ({ id })));
  return top;
}

export class Creator {
  private start: Point | null = null;
  private cur: Point | null = null;
  private pen: Anchor[] = [];
  private penDrag = false;
  private hoverPt: Point | null = null;

  constructor(private view: CanvasView, private ix: Interaction) {}

  reset(): void {
    if (this.pen.length >= 2) this.finishPen(false);
    this.start = null;
    this.cur = null;
    this.pen = [];
    this.penDrag = false;
    store.interacting.value = null;
    this.view.requestOverlay();
  }

  get busy(): boolean {
    return !!this.start || this.pen.length > 0;
  }

  down(p: Point, _sp: Point, e: PointerEvent): void {
    const tool = store.tool.value;
    if (tool === 'pen') {
      if (this.pen.length >= 2) {
        const f = this.pen[0];
        const sp = store.toScreen(f);
        const cp = store.toScreen(p);
        if (Math.hypot(sp.x - cp.x, sp.y - cp.y) < 8) {
          this.finishPen(true);
          return;
        }
      }
      this.pen.push({ x: p.x, y: p.y, hx: 0, hy: 0, smooth: false });
      this.penDrag = true;
      store.interacting.value = 'create';
      this.view.requestOverlay();
      return;
    }
    if (tool === 'image') {
      this.ix.cmd.pickImage(p);
      return;
    }
    this.start = p;
    this.cur = p;
    store.interacting.value = 'create';
    void e;
  }

  move(p: Point, _sp: Point, e: PointerEvent): void {
    this.hoverPt = p;
    if (store.tool.value === 'pen') {
      if (this.penDrag && this.pen.length) {
        const a = this.pen[this.pen.length - 1];
        a.hx = p.x - a.x;
        a.hy = p.y - a.y;
        a.smooth = Math.hypot(a.hx, a.hy) * store.viewport.value.zoom > 3;
      }
      this.view.requestOverlay();
      return;
    }
    if (!this.start) return;
    let x = p.x, y = p.y;
    if (e.shiftKey) {
      const dx = x - this.start.x, dy = y - this.start.y;
      if (store.tool.value === 'line') {
        const a = Math.round(Math.atan2(dy, dx) / (Math.PI / 4)) * (Math.PI / 4);
        const l = Math.hypot(dx, dy);
        x = this.start.x + Math.cos(a) * l;
        y = this.start.y + Math.sin(a) * l;
      } else {
        const s = Math.max(Math.abs(dx), Math.abs(dy));
        x = this.start.x + Math.sign(dx || 1) * s;
        y = this.start.y + Math.sign(dy || 1) * s;
      }
    }
    this.cur = { x, y };
    this.view.requestOverlay();
  }

  hover(p: Point): void {
    this.hoverPt = p;
    if (store.tool.value === 'pen') this.view.requestOverlay();
  }

  up(_p: Point, e: PointerEvent): void {
    if (store.tool.value === 'pen') {
      this.penDrag = false;
      return;
    }
    const s = this.start, c = this.cur;
    this.start = null;
    this.cur = null;
    store.interacting.value = null;
    if (!s || !c) return;
    const tool = store.tool.value;
    const alt = e.altKey;
    let x0 = Math.min(s.x, c.x), y0 = Math.min(s.y, c.y);
    let w = Math.abs(c.x - s.x), h = Math.abs(c.y - s.y);
    if (alt) {
      x0 = s.x - w;
      y0 = s.y - h;
      w *= 2;
      h *= 2;
    }
    const dragged = w * store.viewport.value.zoom > 2 || h * store.viewport.value.zoom > 2;
    const origin = { x: Math.round(x0), y: Math.round(y0) };
    const size = { w: Math.max(1, Math.round(w)), h: Math.max(1, Math.round(h)) };
    let ids: number[] = [];
    switch (tool) {
      case 'frame': {
        const sz = dragged ? size : { w: 100, h: 100 };
        const cont = containerAt(dragged ? origin : s);
        if (cont) ids = insertAt(dragged ? origin : s, 'free', null, null, [['fill', '#FFFFFF']], sz);
        else ids = insertAt(dragged ? origin : s, 'screen', uniqueName('Frame'), null, [['fill', '#FFFFFF']], sz);
        break;
      }
      case 'rect':
        ids = insertAt(dragged ? origin : s, 'rect', null, null, [['fill', '#D9D9D9']], dragged ? size : { w: 100, h: 100 });
        break;
      case 'ellipse':
        ids = insertAt(dragged ? origin : s, 'ellipse', null, null, [['fill', '#D9D9D9']], dragged ? size : { w: 100, h: 100 });
        break;
      case 'line': {
        const dx = c.x - s.x, dy = c.y - s.y;
        const len = Math.max(1, Math.round(Math.hypot(dx, dy) || 100));
        const ang = dragged ? Math.round((Math.atan2(dy, dx) * 180) / Math.PI) : 0;
        const cx = dragged ? (s.x + c.x) / 2 : s.x + len / 2, cy = dragged ? (s.y + c.y) / 2 : s.y;
        const props: [string, string][] = [['stroke', '1,#000000']];
        if (ang) props.push(['rotate', String(ang)]);
        ids = insertAt({ x: cx - len / 2, y: cy }, 'line', null, null, props, { w: len, h: 0 });
        break;
      }
      case 'text': {
        const props: [string, string][] = [['size', '16'], ['color', '#000000']];
        ids = insertAt(dragged ? origin : s, 'text', null, 'Text', props, dragged ? { w: size.w, h: size.h } : null);
        if (ids.length) {
          this.ix.setTool('move');
          requestAnimationFrame(() => store.editText({ id: ids[0] }));
          return;
        }
        break;
      }
    }
    this.ix.setTool('move');
    void ids;
  }

  private finishPen(closed: boolean): void {
    const pts = this.pen;
    this.pen = [];
    this.penDrag = false;
    store.interacting.value = null;
    if (pts.length < 2) {
      this.view.requestOverlay();
      return;
    }
    let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
    for (const a of pts) {
      for (const [x, y] of [[a.x, a.y], [a.x + a.hx, a.y + a.hy], [a.x - a.hx, a.y - a.hy]]) {
        x0 = Math.min(x0, x);
        y0 = Math.min(y0, y);
        x1 = Math.max(x1, x);
        y1 = Math.max(y1, y);
      }
    }
    const r = (v: number) => fmtNum(Math.round(v * 10) / 10);
    const ox = Math.floor(x0), oy = Math.floor(y0);
    const segs: string[] = [`M${r(pts[0].x - ox)} ${r(pts[0].y - oy)}`];
    const seg = (a: Anchor, b: Anchor) => {
      if (!a.smooth && !b.smooth) segs.push(`L${r(b.x - ox)} ${r(b.y - oy)}`);
      else segs.push(`C${r(a.x + a.hx - ox)} ${r(a.y + a.hy - oy)} ${r(b.x - b.hx - ox)} ${r(b.y - b.hy - oy)} ${r(b.x - ox)} ${r(b.y - oy)}`);
    };
    for (let i = 1; i < pts.length; i++) seg(pts[i - 1], pts[i]);
    if (closed) {
      seg(pts[pts.length - 1], pts[0]);
      segs.push('Z');
    }
    const w = Math.max(1, Math.ceil(x1) - ox), h = Math.max(1, Math.ceil(y1) - oy);
    insertAt({ x: ox, y: oy }, 'path', null, null, [['d', segs.join(' ')], ['vw', String(w)], ['vh', String(h)], ['stroke', '2,#000000'], ['fill', closed ? '#D9D9D9' : 'transparent']], { w, h });
    this.ix.setTool('move');
    this.view.requestOverlay();
  }

  key(e: KeyboardEvent): boolean {
    if (store.tool.value === 'pen' && this.pen.length) {
      if (e.key === 'Enter' || e.key === 'Escape') {
        this.finishPen(false);
        return true;
      }
    }
    return false;
  }

  paint(ctx: CanvasRenderingContext2D): void {
    const tool = store.tool.value;
    if (tool === 'pen' && (this.pen.length || this.hoverPt)) {
      const pts = this.pen;
      ctx.strokeStyle = BLUE;
      ctx.lineWidth = 1.5;
      if (pts.length) {
        ctx.beginPath();
        const f = store.toScreen(pts[0]);
        ctx.moveTo(f.x, f.y);
        for (let i = 1; i < pts.length; i++) {
          const a = pts[i - 1], b = pts[i];
          const c1 = store.toScreen({ x: a.x + a.hx, y: a.y + a.hy }), c2 = store.toScreen({ x: b.x - b.hx, y: b.y - b.hy }), e = store.toScreen(b);
          ctx.bezierCurveTo(c1.x, c1.y, c2.x, c2.y, e.x, e.y);
        }
        if (this.hoverPt && !this.penDrag) {
          const l = pts[pts.length - 1];
          const c1 = store.toScreen({ x: l.x + l.hx, y: l.y + l.hy }), e = store.toScreen(this.hoverPt);
          ctx.bezierCurveTo(c1.x, c1.y, e.x, e.y, e.x, e.y);
        }
        ctx.stroke();
        for (const a of pts) {
          const s = store.toScreen(a);
          if (a.smooth) {
            const h1 = store.toScreen({ x: a.x + a.hx, y: a.y + a.hy }), h2 = store.toScreen({ x: a.x - a.hx, y: a.y - a.hy });
            ctx.lineWidth = 1;
            ctx.beginPath();
            ctx.moveTo(h1.x, h1.y);
            ctx.lineTo(h2.x, h2.y);
            ctx.stroke();
            for (const h of [h1, h2]) {
              ctx.beginPath();
              ctx.arc(h.x, h.y, 3, 0, Math.PI * 2);
              ctx.fillStyle = '#FFFFFF';
              ctx.fill();
              ctx.stroke();
            }
          }
          ctx.fillStyle = '#FFFFFF';
          ctx.lineWidth = 1.5;
          ctx.fillRect(s.x - 3.5, s.y - 3.5, 7, 7);
          ctx.strokeRect(s.x - 3.5, s.y - 3.5, 7, 7);
        }
      }
      return;
    }
    if (!this.start || !this.cur) return;
    const a = store.toScreen(this.start), b = store.toScreen(this.cur);
    ctx.strokeStyle = BLUE;
    ctx.lineWidth = 1;
    if (tool === 'line') {
      ctx.beginPath();
      ctx.moveTo(a.x, a.y);
      ctx.lineTo(b.x, b.y);
      ctx.stroke();
      const len = Math.hypot(this.cur.x - this.start.x, this.cur.y - this.start.y);
      pill(ctx, fmtNum(Math.round(len)), (a.x + b.x) / 2, Math.max(a.y, b.y) + 8, BLUE);
      return;
    }
    const x = Math.min(a.x, b.x), y = Math.min(a.y, b.y), w = Math.abs(a.x - b.x), h = Math.abs(a.y - b.y);
    if (tool === 'ellipse') {
      ctx.beginPath();
      ctx.ellipse(x + w / 2, y + h / 2, w / 2, h / 2, 0, 0, Math.PI * 2);
      ctx.stroke();
    }
    ctx.strokeRect(Math.round(x) + 0.5, Math.round(y) + 0.5, Math.round(w), Math.round(h));
    ctx.font = UI_FONT;
    const z = store.viewport.value.zoom;
    pill(ctx, `${fmtNum(Math.round(w / z))} \u00d7 ${fmtNum(Math.round(h / z))}`, x + w / 2, y + h + 8, BLUE);
  }
}
