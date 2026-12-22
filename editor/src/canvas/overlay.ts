import { store, keyOf, type Rect } from '../state/store';
import type { RNode } from '../state/types';
import { indexTree } from './renderer';
import { apply, boundsOf, type Mat } from './geom';
import type { CanvasView } from './view';

export const BLUE = '#0D99FF';
export const RED = '#F24822';
export const MAGENTA = '#FF24BD';
export const UI_FONT = '500 11px Inter, "Inter Variable", system-ui, -apple-system, sans-serif';

export function screenMat(): Mat {
  const v = store.viewport.value;
  return [v.zoom, 0, 0, v.zoom, -v.x * v.zoom, -v.y * v.zoom];
}

export function quad(n: { m: Mat | number[]; w: number; h: number }): [number, number][] {
  const v = store.viewport.value;
  const m = n.m as Mat;
  const pts: [number, number][] = [apply(m, 0, 0), apply(m, n.w, 0), apply(m, n.w, n.h), apply(m, 0, n.h)];
  return pts.map(([x, y]) => [(x - v.x) * v.zoom, (y - v.y) * v.zoom]);
}

export function strokeQuad(ctx: CanvasRenderingContext2D, q: [number, number][], color: string, width: number): void {
  ctx.beginPath();
  ctx.moveTo(q[0][0], q[0][1]);
  for (let i = 1; i < 4; i++) ctx.lineTo(q[i][0], q[i][1]);
  ctx.closePath();
  ctx.strokeStyle = color;
  ctx.lineWidth = width;
  ctx.stroke();
}

export function screenRect(r: Rect): Rect {
  const v = store.viewport.value;
  return { x: (r.x - v.x) * v.zoom, y: (r.y - v.y) * v.zoom, w: r.w * v.zoom, h: r.h * v.zoom };
}

export function pill(ctx: CanvasRenderingContext2D, text: string, cx: number, y: number, bg: string, fg = '#FFFFFF'): void {
  ctx.font = UI_FONT;
  const w = Math.ceil(ctx.measureText(text).width) + 10;
  const h = 16;
  const x = Math.round(cx - w / 2);
  ctx.fillStyle = bg;
  ctx.beginPath();
  ctx.roundRect(x, Math.round(y), w, h, 3);
  ctx.fill();
  ctx.fillStyle = fg;
  ctx.textBaseline = 'middle';
  ctx.textAlign = 'center';
  ctx.fillText(text, x + w / 2, Math.round(y) + h / 2 + 0.5);
}

export function fmtNum(v: number): string {
  const r = Math.round(v * 100) / 100;
  return Number.isInteger(r) ? String(r) : r.toFixed(Math.abs(r * 10 - Math.round(r * 10)) < 1e-9 ? 1 : 2);
}

export function handlePoints(q: [number, number][]): [number, number][] {
  const mid = (a: [number, number], b: [number, number]): [number, number] => [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
  return [q[0], mid(q[0], q[1]), q[1], mid(q[1], q[2]), q[2], mid(q[2], q[3]), q[3], mid(q[3], q[0])];
}

export function drawHandle(ctx: CanvasRenderingContext2D, x: number, y: number): void {
  const s = 7;
  ctx.fillStyle = '#FFFFFF';
  ctx.strokeStyle = BLUE;
  ctx.lineWidth = 1;
  ctx.fillRect(Math.round(x - s / 2) + 0.5, Math.round(y - s / 2) + 0.5, s, s);
  ctx.strokeRect(Math.round(x - s / 2) + 0.5, Math.round(y - s / 2) + 0.5, s, s);
}

export function selectionQuad(): [number, number][] | null {
  const nodes = store.selectedNodes.value;
  if (!nodes.length) return null;
  if (nodes.length === 1) return quad(nodes[0] as { m: Mat; w: number; h: number });
  const b = store.selectionBounds.value!;
  const r = screenRect(b);
  return [[r.x, r.y], [r.x + r.w, r.y], [r.x + r.w, r.y + r.h], [r.x, r.y + r.h]];
}

export function frameTitleRect(ctx: CanvasRenderingContext2D, n: RNode): Rect | null {
  const v = store.viewport.value;
  const b = boundsOf(n.m as Mat, 0, 0, n.w, n.h);
  const sw = b.w * v.zoom;
  if (sw < 24) return null;
  const x = (b.x - v.x) * v.zoom;
  const y = (b.y - v.y) * v.zoom;
  ctx.font = UI_FONT;
  const label = n.name ?? n.path ?? n.kind;
  const tw = Math.min(ctx.measureText(label).width, sw);
  return { x, y: y - 20, w: Math.max(tw, 12), h: 18 };
}

export function paintFrameTitles(ctx: CanvasRenderingContext2D, view: CanvasView): void {
  const tree = store.tree.value;
  if (!tree) return;
  const ix = indexTree(tree);
  const v = store.viewport.value;
  const selTop = new Set(store.selection.value.map((s) => keyOf(s)));
  const hov = store.hover.value;
  ctx.font = UI_FONT;
  ctx.textBaseline = 'alphabetic';
  ctx.textAlign = 'left';
  for (const n of ix.roots) {
    if (!n.visible) continue;
    const b = boundsOf(n.m as Mat, 0, 0, n.w, n.h);
    const sw = b.w * v.zoom;
    if (sw < 24) continue;
    const x = Math.round((b.x - v.x) * v.zoom);
    const y = Math.round((b.y - v.y) * v.zoom) - 6;
    if (y < -20 || y > view.cssH + 20 || x > view.cssW || x + sw < 0) continue;
    const anim = view.anim.get(keyOf(n));
    const label = n.name ?? n.path ?? n.kind;
    const selected = selTop.has(keyOf(n));
    const hovered = hov && hov.id === n.id && !hov.sub;
    ctx.fillStyle = selected || hovered ? BLUE : '#6E6E73';
    ctx.globalAlpha = anim ? anim.a : 1;
    let text = label;
    if (ctx.measureText(text).width > sw) {
      while (text.length > 1 && ctx.measureText(text + '\u2026').width > sw) text = text.slice(0, -1);
      text += '\u2026';
    }
    ctx.fillText(text, x, y);
  }
  ctx.globalAlpha = 1;
}

export function paintBase(ctx: CanvasRenderingContext2D, view: CanvasView): void {
  paintFrameTitles(ctx, view);
  const idx = store.index.value;
  const hov = store.hover.value;
  const selKeys = new Set(store.selection.value.map(keyOf));
  if (hov && !selKeys.has(keyOf(hov)) && !store.interacting.value) {
    const n = idx.get(keyOf(hov));
    if (n) strokeQuad(ctx, quad(n as { m: Mat; w: number; h: number }), BLUE, 1.5);
  }
  const nodes = store.selectedNodes.value;
  const editing = store.editingText.value;
  const ghosted = nodes.some((n) => view.hidden.has(keyOf(n)));
  if (nodes.length && !ghosted) {
    if (nodes.length > 1) for (const n of nodes) strokeQuad(ctx, quad(n as { m: Mat; w: number; h: number }), BLUE, 1);
    const q = selectionQuad()!;
    strokeQuad(ctx, q, BLUE, 1);
    const busy = store.interacting.value;
    if (!editing && busy !== 'move' && busy !== 'marquee') {
      const hp = handlePoints(q);
      for (let i = 0; i < 8; i += 2) drawHandle(ctx, hp[i][0], hp[i][1]);
    }
    if (!editing) {
      const b = nodes.length === 1 ? nodes[0] : null;
      const w = b ? b.w : store.selectionBounds.value!.w;
      const h = b ? b.h : store.selectionBounds.value!.h;
      const ys = q.map((p) => p[1]);
      const xs = q.map((p) => p[0]);
      const bottom = Math.max(...ys);
      const cx = (Math.min(...xs) + Math.max(...xs)) / 2;
      pill(ctx, `${fmtNum(w)} \u00d7 ${fmtNum(h)}`, cx, bottom + 6, BLUE);
    }
  }
  const dId = store.activeDefect.value;
  if (dId) {
    const d = store.defects.value.find((x) => x.id === dId);
    if (d) {
      const r = screenRect({ x: d.rect[0], y: d.rect[1], w: d.rect[2], h: d.rect[3] });
      ctx.fillStyle = 'rgba(242,72,34,0.08)';
      ctx.fillRect(r.x, r.y, r.w, r.h);
      ctx.strokeStyle = RED;
      ctx.lineWidth = 1.5;
      ctx.setLineDash([4, 3]);
      ctx.strokeRect(r.x, r.y, r.w, r.h);
      ctx.setLineDash([]);
    }
  }
}
