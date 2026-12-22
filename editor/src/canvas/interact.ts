import { batch } from '@preact/signals';
import { store, keyOf, sameRef, type Point, type Rect, nodeRect, unionRect } from '../state/store';
import type { RNode, Op, Tool } from '../state/types';
import type { CanvasView } from './view';
import { hitDeepest, pickTarget, chainOf, deeperTarget, contains } from './hit';
import { indexTree, parentKeyOf } from './renderer';
import { apply, invert, applyVec, rotationOf, type Mat } from './geom';
import { BLUE, RED, quad, handlePoints, selectionQuad, screenRect, pill, fmtNum, strokeQuad, frameTitleRect } from './overlay';
import { TextEditor } from './textedit';
import { Creator } from './create';
import { Commands } from './commands';

type Gesture =
  | { kind: 'pan'; sx: number; sy: number; vx: number; vy: number }
  | { kind: 'press'; start: Point; screen: Point; target: RNode | null; wasSelected: boolean; shift: boolean; frameBg: boolean; title: boolean }
  | { kind: 'marquee'; start: Point; cur: Point; add: boolean; base: { id: number; sub: string | null }[]; scope: string | null }
  | MoveGesture
  | ResizeGesture
  | RotateGesture;

interface MoveItem {
  n: RNode;
  mode: 'root' | 'free' | 'auto';
  x0: number;
  y0: number;
  parent: RNode | null;
}

interface MoveGesture {
  kind: 'move';
  start: Point;
  items: MoveItem[];
  bounds: Rect;
  merge: string;
  reorder: boolean;
  container: RNode | null;
  index: number;
  guides: Guide[];
  readouts: Readout[];
  ghost: { surface: OffscreenCanvas | HTMLCanvasElement; ox: number; oy: number; s: number } | null;
  cur: Point;
  applied: boolean;
  line: { x0: number; y0: number; x1: number; y1: number } | null;
}

interface ResizeGesture {
  kind: 'resize';
  handle: number;
  start: Point;
  n: RNode;
  mode: 'root' | 'free' | 'auto';
  box: { x: number; y: number; w: number; h: number };
  rot: number;
  merge: string;
  applied: boolean;
  textHug: boolean;
}

interface RotateGesture {
  kind: 'rotate';
  n: RNode;
  center: Point;
  a0: number;
  r0: number;
  merge: string;
  applied: boolean;
}

interface Guide {
  axis: 'x' | 'y';
  at: number;
  from: number;
  to: number;
}

interface Readout {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
  label: string;
}

let gestureSeq = 0;

const RESIZE_CURSORS = ['nwse-resize', 'ns-resize', 'nesw-resize', 'ew-resize', 'nwse-resize', 'ns-resize', 'nesw-resize', 'ew-resize'];
const ROTATE_CURSOR = `url("data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path d="M6 15a7 7 0 0 1 9-9" fill="none" stroke="white" stroke-width="4" stroke-linecap="round"/><path d="M6 15a7 7 0 0 1 9-9" fill="none" stroke="black" stroke-width="1.6" stroke-linecap="round"/><path d="M13 3.5l3 2.6-3 2.6M3.6 13l2.6 3 2.6-3" fill="none" stroke="black" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg>')}") 12 12, crosshair`;

export function isTypingTarget(t: EventTarget | null): boolean {
  const el = t as HTMLElement | null;
  if (!el || !el.tagName) return false;
  const tag = el.tagName;
  return tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || el.isContentEditable;
}

export class Interaction {
  el: HTMLElement;
  g: Gesture | null = null;
  space = false;
  alt = false;
  shift = false;
  meta = false;
  pointer: Point = { x: 0, y: 0 };
  pointerIn = false;
  text: TextEditor;
  creator: Creator;
  cmd: Commands;
  private disposers: (() => void)[] = [];
  private gestureZoom = 1;
  private lastClick = { t: 0, x: 0, y: 0 };

  constructor(public view: CanvasView) {
    this.el = view.host;
    this.text = new TextEditor(view);
    this.creator = new Creator(view, this);
    this.cmd = new Commands(view, this);
    const on = <K extends keyof HTMLElementEventMap>(t: HTMLElement | Window, ev: K, fn: (e: HTMLElementEventMap[K]) => void, opts?: AddEventListenerOptions) => {
      t.addEventListener(ev, fn as EventListener, opts);
      this.disposers.push(() => t.removeEventListener(ev, fn as EventListener, opts));
    };
    on(this.el, 'pointerdown', (e) => this.down(e));
    on(this.el, 'pointermove', (e) => this.move(e));
    on(this.el, 'pointerup', (e) => this.up(e));
    on(this.el, 'pointercancel', (e) => this.cancel(e));
    on(this.el, 'pointerleave', () => {
      this.pointerIn = false;
      if (!this.g) store.setHover(null);
    });
    on(this.el, 'pointerenter', () => {
      this.pointerIn = true;
    });
    on(this.el, 'wheel', (e) => this.wheel(e), { passive: false });
    on(this.el, 'dblclick', (e) => this.dbl(e as MouseEvent));
    on(this.el, 'contextmenu', (e) => e.preventDefault());
    on(this.el, 'gesturestart' as keyof HTMLElementEventMap, (e) => {
      e.preventDefault();
      this.gestureZoom = store.viewport.value.zoom;
    });
    on(this.el, 'gesturechange' as keyof HTMLElementEventMap, (e) => {
      e.preventDefault();
      const ge = e as unknown as { scale: number; clientX: number; clientY: number };
      const r = this.el.getBoundingClientRect();
      store.zoomAt({ x: ge.clientX - r.left, y: ge.clientY - r.top }, this.gestureZoom * ge.scale);
    });
    on(window, 'keydown', (e) => this.key(e as KeyboardEvent, true));
    on(window, 'keyup', (e) => this.key(e as KeyboardEvent, false));
    on(window, 'blur', () => {
      this.space = this.alt = this.shift = this.meta = false;
      this.updateCursor();
    });
    view.painters.push((ctx) => this.paint(ctx));
    this.disposers.push(store.on('edit-text', (r) => this.text.open(r)));
  }

  dispose(): void {
    for (const d of this.disposers) d();
    this.text.close(false);
  }

  local(e: { clientX: number; clientY: number }): Point {
    const r = this.el.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  }

  tol(): number {
    return 3 / store.viewport.value.zoom;
  }

  private down(e: PointerEvent): void {
    this.el.focus({ preventScroll: true });
    const sp = this.local(e);
    const p = store.toPage(sp);
    this.pointer = sp;
    this.syncMods(e);
    if (this.text.active) this.text.close(true);
    if (e.button === 1 || (e.button === 0 && (this.space || store.tool.value === 'hand'))) {
      e.preventDefault();
      const v = store.viewport.value;
      this.g = { kind: 'pan', sx: sp.x, sy: sp.y, vx: v.x, vy: v.y };
      store.interacting.value = 'pan';
      this.el.setPointerCapture(e.pointerId);
      this.updateCursor();
      return;
    }
    if (e.button !== 0) return;
    const tree = store.tree.value;
    if (!tree) return;
    const tool = store.tool.value;
    if (tool !== 'move') {
      this.el.setPointerCapture(e.pointerId);
      this.creator.down(p, sp, e);
      return;
    }
    const titleHit = this.titleAt(sp);
    const h = this.handleAt(sp);
    if (h && (h.kind === 'resize' || !titleHit)) {
      this.el.setPointerCapture(e.pointerId);
      if (h.kind === 'resize') this.startResize(h.index, p);
      else this.startRotate(p);
      return;
    }
    let target: RNode | null = null;
    let frameBg = false;
    if (titleHit) target = titleHit;
    else {
      const deep = hitDeepest(tree, p, this.tol());
      if (deep) {
        target = pickTarget(tree, deep, store.selection.value, e.metaKey || e.ctrlKey);
        const ix = indexTree(tree);
        const isRoot = parentKeyOf(target) == null;
        if (isRoot && (ix.kids.get(keyOf(target))?.length ?? 0) > 0 && !store.isSelected(target)) frameBg = true;
      }
    }
    const wasSelected = !!target && store.isSelected(target);
    if (target && !frameBg) {
      if (e.shiftKey) store.select([target], 'toggle');
      else if (!wasSelected) store.select([target]);
    }
    this.g = { kind: 'press', start: p, screen: sp, target, wasSelected, shift: e.shiftKey, frameBg, title: !!titleHit };
    this.el.setPointerCapture(e.pointerId);
  }

  private move(e: PointerEvent): void {
    const sp = this.local(e);
    this.pointer = sp;
    this.syncMods(e);
    const p = store.toPage(sp);
    const g = this.g;
    if (!g) {
      if (store.tool.value !== 'move' && !this.space) {
        this.creator.move(p, sp, e);
        this.updateCursor();
        store.setHover(null);
        return;
      }
      this.hoverAt(sp, e);
      return;
    }
    switch (g.kind) {
      case 'pan': {
        const z = store.viewport.value.zoom;
        store.setViewport({ x: g.vx - (sp.x - g.sx) / z, y: g.vy - (sp.y - g.sy) / z });
        break;
      }
      case 'press': {
        if (Math.hypot(sp.x - g.screen.x, sp.y - g.screen.y) < 3) return;
        if (!g.target || g.frameBg) {
          const scope = g.frameBg && g.target ? keyOf(g.target) : null;
          const base = g.shift ? [...store.selection.value] : [];
          this.g = { kind: 'marquee', start: g.start, cur: p, add: g.shift, base, scope };
          store.interacting.value = 'marquee';
          if (!g.shift) store.clearSelection();
          this.marquee(p);
        } else {
          if (g.shift && !store.isSelected(g.target)) store.select([g.target], 'add');
          this.startMove(g.start, p);
        }
        break;
      }
      case 'marquee':
        this.marquee(p);
        break;
      case 'move':
        this.dragMove(p);
        break;
      case 'resize':
        this.dragResize(p);
        break;
      case 'rotate':
        this.dragRotate(p);
        break;
    }
    this.view.requestOverlay();
  }

  private up(e: PointerEvent): void {
    const g = this.g;
    if (this.el.hasPointerCapture(e.pointerId)) this.el.releasePointerCapture(e.pointerId);
    if (store.tool.value !== 'move' && !g) {
      this.creator.up(store.toPage(this.local(e)), e);
      return;
    }
    this.g = null;
    if (!g) return;
    if (g.kind === 'press') {
      if (g.frameBg && g.target) {
        if (g.shift) store.select([g.target], 'toggle');
        else store.select([g.target]);
      } else if (!g.target) {
        if (!g.shift) store.clearSelection();
      } else if (g.wasSelected && !g.shift && store.selection.value.length > 1) store.select([g.target]);
      else if (g.wasSelected && g.shift) store.select([g.target], 'toggle');
    }
    if (g.kind === 'move') this.endMove(g);
    store.interacting.value = null;
    this.updateCursor();
    this.view.request();
  }

  private cancel(e: PointerEvent): void {
    this.abort();
    if (this.el.hasPointerCapture(e.pointerId)) this.el.releasePointerCapture(e.pointerId);
  }

  abort(): boolean {
    const g = this.g;
    if (!g) return false;
    this.g = null;
    if ((g.kind === 'move' || g.kind === 'resize' || g.kind === 'rotate') && g.applied) store.undo();
    if (g.kind === 'move') {
      this.view.hidden.clear();
      store.select(g.items.map((i) => i.n));
    }
    store.interacting.value = null;
    this.view.request();
    this.updateCursor();
    return true;
  }

  private dbl(e: MouseEvent): void {
    if (store.tool.value !== 'move') return;
    const tree = store.tree.value;
    if (!tree) return;
    const sp = this.local(e);
    const p = store.toPage(sp);
    const deep = hitDeepest(tree, p, this.tol());
    if (!deep) return;
    const sel = store.selectedNodes.value;
    let next: RNode | null = null;
    if (sel.length === 1) {
      const cur = sel[0];
      if (cur.kind === 'text' && contains(cur, p, this.tol())) {
        store.editText(cur);
        return;
      }
      next = deeperTarget(tree, deep, cur);
    }
    if (!next) next = pickTarget(tree, deep, store.selection.value, false);
    if (next) {
      store.select([next]);
      if (next.kind === 'text' && sel.length === 1 && sameRef(sel[0], next)) store.editText(next);
    }
  }

  private wheel(e: WheelEvent): void {
    e.preventDefault();
    const sp = this.local(e);
    let dx = e.deltaX, dy = e.deltaY;
    if (e.deltaMode === 1) {
      dx *= 16;
      dy *= 16;
    } else if (e.deltaMode === 2) {
      dx *= 400;
      dy *= 400;
    }
    if (e.ctrlKey || e.metaKey) {
      const c = Math.max(-60, Math.min(60, dy));
      const k = e.ctrlKey && !e.metaKey && Math.abs(dy) < 50 && e.deltaMode === 0 ? 0.011 : 0.006;
      store.zoomAt(sp, store.viewport.value.zoom * Math.exp(-c * k));
    } else {
      if (e.shiftKey && dx === 0) {
        dx = dy;
        dy = 0;
      }
      store.panBy(-dx, -dy);
    }
    if (this.g && (this.g.kind === 'move' || this.g.kind === 'marquee')) {
      const p = store.toPage(sp);
      if (this.g.kind === 'move') this.dragMove(p);
      else this.marquee(p);
    }
  }

  private syncMods(e: { altKey: boolean; shiftKey: boolean; metaKey: boolean; ctrlKey: boolean }): void {
    const changed = this.alt !== e.altKey || this.shift !== e.shiftKey;
    this.alt = e.altKey;
    this.shift = e.shiftKey;
    this.meta = e.metaKey || e.ctrlKey;
    if (changed) this.view.requestOverlay();
  }

  private key(e: KeyboardEvent, down: boolean): void {
    if (isTypingTarget(e.target) && e.target !== this.el) return;
    const prevAlt = this.alt;
    this.alt = e.altKey;
    this.shift = e.shiftKey;
    this.meta = e.metaKey || e.ctrlKey;
    if (prevAlt !== this.alt) this.view.requestOverlay();
    if (e.code === 'Space') {
      if (this.text.active) return;
      e.preventDefault();
      if (this.space !== down) {
        this.space = down;
        this.updateCursor();
      }
      return;
    }
    if (!down) return;
    if (this.cmd.handleKey(e)) {
      e.preventDefault();
      e.stopPropagation();
    }
  }

  setTool(t: Tool): void {
    this.creator.reset();
    store.setTool(t);
    this.updateCursor();
  }

  updateCursor(): void {
    let c = 'default';
    const g = this.g;
    if (g?.kind === 'pan') c = 'grabbing';
    else if (this.space || store.tool.value === 'hand') c = 'grab';
    else if (g?.kind === 'resize') c = RESIZE_CURSORS[(g.handle + 8 + Math.round(g.rot / 45)) % 8];
    else if (g?.kind === 'rotate') c = ROTATE_CURSOR;
    else if (store.tool.value === 'text') c = 'text';
    else if (store.tool.value !== 'move') c = 'crosshair';
    else {
      const h = this.handleAt(this.pointer);
      if (h?.kind === 'resize') c = RESIZE_CURSORS[(h.index + 8 + Math.round(this.selRotation() / 45)) % 8];
      else if (h?.kind === 'rotate' && !this.titleAt(this.pointer)) c = ROTATE_CURSOR;
    }
    if (this.el.style.cursor !== c) this.el.style.cursor = c;
  }

  private selRotation(): number {
    const s = store.selectedNodes.value;
    return s.length === 1 ? rotationOf(s[0].m as Mat) : 0;
  }

  private hoverAt(sp: Point, e: PointerEvent): void {
    const tree = store.tree.value;
    this.updateCursor();
    if (!tree || store.tool.value !== 'move' || this.space) {
      store.setHover(null);
      return;
    }
    const t = this.titleAt(sp);
    const hd = this.handleAt(sp);
    if (hd && (hd.kind === 'resize' || !t)) {
      store.setHover(null);
      return;
    }
    if (t) {
      store.setHover(t);
      return;
    }
    const p = store.toPage(sp);
    const deep = hitDeepest(tree, p, this.tol());
    if (!deep) {
      store.setHover(null);
      return;
    }
    const target = pickTarget(tree, deep, store.selection.value, e.metaKey || e.ctrlKey);
    store.setHover(target);
  }

  titleAt(sp: Point): RNode | null {
    const tree = store.tree.value;
    if (!tree) return null;
    const ctx = this.view.octx;
    ctx.save();
    const ix = indexTree(tree);
    let hit: RNode | null = null;
    for (const n of ix.roots) {
      if (!n.visible) continue;
      const r = frameTitleRect(ctx, n);
      if (r && sp.x >= r.x && sp.x <= r.x + r.w && sp.y >= r.y && sp.y <= r.y + r.h) hit = n;
    }
    ctx.restore();
    return hit;
  }

  handleAt(sp: Point): { kind: 'resize'; index: number } | { kind: 'rotate' } | null {
    if (store.tool.value !== 'move' || this.space) return null;
    const sel = store.selectedNodes.value;
    if (!sel.length || store.editingText.value) return null;
    const q = selectionQuad();
    if (!q) return null;
    const hp = handlePoints(q);
    for (let i = 0; i < 8; i += 2) if (Math.hypot(sp.x - hp[i][0], sp.y - hp[i][1]) <= 6) return { kind: 'resize', index: i };
    const ww = Math.hypot(q[1][0] - q[0][0], q[1][1] - q[0][1]);
    const hh = Math.hypot(q[3][0] - q[0][0], q[3][1] - q[0][1]);
    for (let i = 1; i < 8; i += 2) {
      const a = hp[i - 1], b = hp[(i + 1) % 8];
      const len = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
      const t = ((sp.x - a[0]) * (b[0] - a[0]) + (sp.y - a[1]) * (b[1] - a[1])) / (len * len);
      if (t < 0.0 || t > 1) continue;
      const px = a[0] + (b[0] - a[0]) * t, py = a[1] + (b[1] - a[1]) * t;
      const edgeLen = i === 1 || i === 5 ? ww : hh;
      if (edgeLen < 10) continue;
      if (Math.hypot(sp.x - px, sp.y - py) <= 4) return { kind: 'resize', index: i };
    }
    if (sel.length === 1) {
      for (let i = 0; i < 8; i += 2) {
        const d = Math.hypot(sp.x - hp[i][0], sp.y - hp[i][1]);
        if (d > 6 && d <= 20 && !this.insideQuad(q, sp)) return { kind: 'rotate' };
      }
    }
    return null;
  }

  private insideQuad(q: [number, number][], p: Point): boolean {
    let inside = false;
    for (let i = 0, j = 3; i < 4; j = i++) {
      const [xi, yi] = q[i], [xj, yj] = q[j];
      if (yi > p.y !== yj > p.y && p.x < ((xj - xi) * (p.y - yi)) / (yj - yi) + xi) inside = !inside;
    }
    return inside;
  }

  modeOf(n: RNode): { mode: 'root' | 'free' | 'auto'; parent: RNode | null } {
    const parent = store.parentOf(n) ?? null;
    if (!parent) return { mode: 'root', parent: null };
    const dir = parent.layout?.dir;
    if (dir && dir !== 'none' && dir !== 'free' && !this.isAbs(n)) return { mode: 'auto', parent };
    return { mode: 'free', parent };
  }

  isAbs(n: RNode): boolean {
    const info = store.node(n.id, n.sub);
    return !!info?.props?.some(([k, v]) => k === 'pos' && v === 'abs');
  }

  localPos(n: RNode, parent: RNode | null): { x: number; y: number } {
    const m = n.m as Mat;
    const c = apply(m, n.w / 2, n.h / 2);
    const ux = c[0] - n.w / 2, uy = c[1] - n.h / 2;
    if (!parent) return { x: ux, y: uy };
    const pinv = invert(parent.m as Mat);
    const pc = apply(pinv, c[0], c[1]);
    return { x: pc[0] - n.w / 2, y: pc[1] - n.h / 2 };
  }

  topItems(): RNode[] {
    const sel = store.selectedNodes.value;
    const keys = new Set(sel.map(keyOf));
    return sel.filter((n) => !store.ancestors(n).some((a) => keys.has(keyOf(a))));
  }

  private startMove(start: Point, p: Point): void {
    const nodes = this.topItems().filter((n) => !n.locked && !n.sub);
    if (!nodes.length) return;
    const items: MoveItem[] = nodes.map((n) => {
      const { mode, parent } = this.modeOf(n);
      const lp = this.localPos(n, parent);
      return { n, mode, parent, x0: lp.x, y0: lp.y };
    });
    const reorder = items.length === 1 && items[0].mode === 'auto';
    const bounds = unionRect(nodes.map(nodeRect))!;
    const g: MoveGesture = {
      kind: 'move', start, items, bounds, merge: `move-${++gestureSeq}`, reorder, container: reorder ? items[0].parent : null,
      index: -1, guides: [], readouts: [], ghost: null, cur: p, applied: false, line: null,
    };
    if (reorder) {
      const n = items[0].n;
      const sibs = store.childrenOf(items[0].parent!);
      g.index = sibs.findIndex((s) => sameRef(s, n));
      g.ghost = this.snapshot(n);
      this.view.hidden.add(keyOf(n));
      this.view.request();
    }
    this.g = g;
    store.interacting.value = 'move';
    this.dragMove(p);
  }

  private snapshot(n: RNode): MoveGesture['ghost'] {
    const tree = store.tree.value!;
    const s = Math.min(4, store.viewport.value.zoom * this.view.dpr);
    const vb = indexTree(tree).vb.get(n) ?? nodeRect(n);
    const w = Math.ceil(vb.w * s) + 2, h = Math.ceil(vb.h * s) + 2;
    if (w * h > 16e6 || w <= 0 || h <= 0) return null;
    const surf = typeof OffscreenCanvas !== 'undefined' ? new OffscreenCanvas(w, h) : Object.assign(document.createElement('canvas'), { width: w, height: h });
    const ctx = surf.getContext('2d') as CanvasRenderingContext2D;
    this.view.renderer.drawNodeTree(ctx, tree, n, [s, 0, 0, s, -vb.x * s + 1, -vb.y * s + 1]);
    return { surface: surf, ox: vb.x, oy: vb.y, s };
  }

  private dragMove(p: Point): void {
    const g = this.g as MoveGesture;
    g.cur = p;
    let dx = p.x - g.start.x, dy = p.y - g.start.y;
    if (this.shift && !g.reorder) {
      if (Math.abs(dx) > Math.abs(dy)) dy = 0;
      else dx = 0;
    }
    if (g.reorder) {
      this.reorderAt(g, p);
      return;
    }
    const snapped = this.snap(g, dx, dy);
    dx = snapped.dx;
    dy = snapped.dy;
    const ops: Op[] = [];
    for (const it of g.items) {
      if (it.mode === 'auto') continue;
      let ldx = dx, ldy = dy;
      if (it.parent) {
        const inv = invert(it.parent.m as Mat);
        [ldx, ldy] = applyVec(inv, dx, dy);
      }
      ops.push({ op: 'set', id: it.n.id, props: { x: fmtNum(Math.round(it.x0 + ldx)), y: fmtNum(Math.round(it.y0 + ldy)) } });
    }
    if (ops.length) {
      store.apply(ops, { merge: g.merge });
      g.applied = true;
    }
  }

  private snapTargets(g: MoveGesture): Rect[] {
    const sel = new Set(g.items.map((i) => keyOf(i.n)));
    const first = g.items[0];
    const out: Rect[] = [];
    const sibs = first.parent ? store.childrenOf(first.parent) : store.childrenOf(null);
    for (const s of sibs) if (!sel.has(keyOf(s)) && s.visible) out.push(nodeRect(s));
    if (first.parent) out.push(nodeRect(first.parent));
    return out;
  }

  private snap(g: MoveGesture, dx: number, dy: number): { dx: number; dy: number } {
    g.guides = [];
    g.readouts = [];
    if (this.meta) return { dx: Math.round(dx), dy: Math.round(dy) };
    const thr = 5 / store.viewport.value.zoom;
    const b = g.bounds;
    const r = { x: Math.round(b.x + dx), y: Math.round(b.y + dy), w: b.w, h: b.h };
    const targets = this.snapTargets(g);
    const mxs = [r.x, r.x + r.w / 2, r.x + r.w];
    const mys = [r.y, r.y + r.h / 2, r.y + r.h];
    let bx: number | null = null, by: number | null = null;
    for (const t of targets) {
      for (const tx of [t.x, t.x + t.w / 2, t.x + t.w]) for (const mx of mxs) {
        const d = tx - mx;
        if (Math.abs(d) <= thr && (bx == null || Math.abs(d) < Math.abs(bx))) bx = d;
      }
      for (const ty of [t.y, t.y + t.h / 2, t.y + t.h]) for (const my of mys) {
        const d = ty - my;
        if (Math.abs(d) <= thr && (by == null || Math.abs(d) < Math.abs(by))) by = d;
      }
    }
    const fx = r.x + (bx ?? 0) - b.x, fy = r.y + (by ?? 0) - b.y;
    const fr = { x: b.x + fx, y: b.y + fy, w: b.w, h: b.h };
    const fxs = [fr.x, fr.x + fr.w / 2, fr.x + fr.w];
    const fys = [fr.y, fr.y + fr.h / 2, fr.y + fr.h];
    const parent = g.items[0].parent;
    if (bx != null) {
      for (const x of fxs) {
        const hits = targets.filter((t) => [t.x, t.x + t.w / 2, t.x + t.w].some((tx) => Math.abs(tx - x) < 0.01));
        if (!hits.length) continue;
        let y0 = fr.y, y1 = fr.y + fr.h;
        for (const t of hits) {
          if (parent && Math.abs(t.w - nodeRect(parent).w) < 0.01 && t.x === nodeRect(parent).x && t.y === nodeRect(parent).y) continue;
          y0 = Math.min(y0, t.y);
          y1 = Math.max(y1, t.y + t.h);
          const gap = t.y > fr.y + fr.h ? [fr.y + fr.h, t.y] : t.y + t.h < fr.y ? [t.y + t.h, fr.y] : null;
          if (gap) g.readouts.push({ x0: x, y0: gap[0], x1: x, y1: gap[1], label: fmtNum(gap[1] - gap[0]) });
        }
        g.guides.push({ axis: 'x', at: x, from: y0, to: y1 });
      }
    }
    if (by != null) {
      for (const y of fys) {
        const hits = targets.filter((t) => [t.y, t.y + t.h / 2, t.y + t.h].some((ty) => Math.abs(ty - y) < 0.01));
        if (!hits.length) continue;
        let x0 = fr.x, x1 = fr.x + fr.w;
        for (const t of hits) {
          if (parent && t.x === nodeRect(parent).x && t.y === nodeRect(parent).y && t.w === nodeRect(parent).w) continue;
          x0 = Math.min(x0, t.x);
          x1 = Math.max(x1, t.x + t.w);
          const gap = t.x > fr.x + fr.w ? [fr.x + fr.w, t.x] : t.x + t.w < fr.x ? [t.x + t.w, fr.x] : null;
          if (gap) g.readouts.push({ x0: gap[0], y0: y, x1: gap[1], y1: y, label: fmtNum(gap[1] - gap[0]) });
        }
        g.guides.push({ axis: 'y', at: y, from: x0, to: x1 });
      }
    }
    if (parent) {
      const pr = nodeRect(parent);
      const cy = fr.y + fr.h / 2, cx = fr.x + fr.w / 2;
      if (fr.x > pr.x) g.readouts.push({ x0: pr.x, y0: cy, x1: fr.x, y1: cy, label: fmtNum(fr.x - pr.x) });
      if (fr.x + fr.w < pr.x + pr.w) g.readouts.push({ x0: fr.x + fr.w, y0: cy, x1: pr.x + pr.w, y1: cy, label: fmtNum(pr.x + pr.w - fr.x - fr.w) });
      if (fr.y > pr.y) g.readouts.push({ x0: cx, y0: pr.y, x1: cx, y1: fr.y, label: fmtNum(fr.y - pr.y) });
      if (fr.y + fr.h < pr.y + pr.h) g.readouts.push({ x0: cx, y0: fr.y + fr.h, x1: cx, y1: pr.y + pr.h, label: fmtNum(pr.y + pr.h - fr.y - fr.h) });
    }
    return { dx: fx, dy: fy };
  }

  private containerAt(p: Point, n: RNode): RNode | null {
    const tree = store.tree.value!;
    const deep = hitDeepest(tree, p, 0);
    if (!deep) return null;
    const chain = chainOf(tree, deep);
    const nk = keyOf(n);
    for (const c of chain) {
      if (c.sub) continue;
      if (keyOf(c) === nk) continue;
      if (store.ancestors(c).some((a) => keyOf(a) === nk)) continue;
      if (c.kind === 'text' || c.kind === 'rect' || c.kind === 'image' || c.kind === 'icon' || c.kind === 'ellipse' || c.kind === 'line' || c.kind === 'path' || c.instance) continue;
      if (c.layout) return c;
    }
    return null;
  }

  private reorderAt(g: MoveGesture, p: Point): void {
    const n = g.items[0].n;
    const cont = this.containerAt(p, n) ?? g.container ?? g.items[0].parent;
    if (!cont) return;
    const dir = cont.layout?.dir ?? 'col';
    const free = !cont.layout || dir === 'none' || dir === 'free';
    const nk = keyOf(n);
    if (free) {
      g.line = null;
      return;
    }
    const sibs = store.childrenOf(cont).filter((s) => keyOf(s) !== nk && s.visible);
    const horiz = dir === 'row';
    let index = 0;
    for (const s of sibs) {
      const r = nodeRect(s);
      if (dir === 'grid' || dir === 'wrap') {
        const before = p.y > r.y + r.h || (p.y >= r.y && p.x > r.x + r.w / 2);
        if (before) index++;
      } else if ((horiz ? p.x : p.y) > (horiz ? r.x + r.w / 2 : r.y + r.h / 2)) index++;
    }
    if (keyOf(cont) !== (g.container ? keyOf(g.container) : '') || index !== g.index) {
      store.apply([{ op: 'move', id: n.id, parent: cont.id, index }], { merge: g.merge });
      g.applied = true;
      g.container = store.rnode(cont) ?? cont;
      g.index = index;
    }
    const c2 = store.rnode(g.container!) ?? cont;
    const sib2 = store.childrenOf(c2).filter((s) => keyOf(s) !== nk && s.visible);
    const cr = nodeRect(c2);
    const pad = c2.layout?.pad ?? [0, 0, 0, 0];
    const gap = c2.layout?.gap ?? 0;
    if (horiz) {
      let x: number;
      if (!sib2.length) x = cr.x + pad[3];
      else if (index >= sib2.length) {
        const r = nodeRect(sib2[sib2.length - 1]);
        x = r.x + r.w + Math.max(0, gap) / 2;
      } else {
        const r = nodeRect(sib2[index]);
        x = index === 0 ? r.x - Math.max(0, gap) / 2 : r.x - Math.max(0, gap) / 2;
      }
      g.line = { x0: x, y0: cr.y + pad[0], x1: x, y1: cr.y + cr.h - pad[2] };
    } else {
      let y: number;
      if (!sib2.length) y = cr.y + pad[0];
      else if (index >= sib2.length) {
        const r = nodeRect(sib2[sib2.length - 1]);
        y = r.y + r.h + Math.max(0, gap) / 2;
      } else {
        const r = nodeRect(sib2[index]);
        y = r.y - Math.max(0, gap) / 2;
      }
      g.line = { x0: cr.x + pad[3], y0: y, x1: cr.x + cr.w - pad[1], y1: y };
    }
  }

  private endMove(g: MoveGesture): void {
    if (g.reorder) {
      this.view.hidden.delete(keyOf(g.items[0].n));
      const n = store.rnode(g.items[0].n);
      if (n) store.select([n]);
    }
    this.view.request();
  }

  private startResize(handle: number, p: Point): void {
    const sel = this.topItems();
    if (sel.length !== 1) {
      this.startGroupResize(handle, p);
      return;
    }
    const n = sel[0];
    const { mode, parent } = this.modeOf(n);
    const lp = this.localPos(n, parent);
    const info = store.node(n.id, n.sub);
    const textHug = n.kind === 'text' && !info?.props?.some(([k]) => k === 'w');
    this.g = { kind: 'resize', handle, start: p, n, mode, box: { x: lp.x, y: lp.y, w: n.w, h: n.h }, rot: rotationOf(n.m as Mat), merge: `resize-${++gestureSeq}`, applied: false, textHug };
    store.interacting.value = 'resize';
    this.updateCursor();
  }

  private startGroupResize(handle: number, p: Point): void {
    const items = this.topItems();
    if (!items.length) return;
    const b = unionRect(items.map(nodeRect))!;
    const fake: RNode = { ...items[0], id: -1, m: [1, 0, 0, 1, b.x, b.y], w: b.w, h: b.h };
    const merge = `resize-${++gestureSeq}`;
    const starts = items.map((n) => {
      const mp = this.modeOf(n);
      return { n, ...mp, lp: this.localPos(n, mp.parent) };
    });
    this.g = { kind: 'resize', handle, start: p, n: fake, mode: 'root', box: { x: b.x, y: b.y, w: b.w, h: b.h }, rot: 0, merge, applied: false, textHug: false };
    (this.g as ResizeGesture & { group?: typeof starts }).group = starts;
    store.interacting.value = 'resize';
  }

  private dragResize(p: Point): void {
    const g = this.g as ResizeGesture & { group?: { n: RNode; mode: string; parent: RNode | null; lp: { x: number; y: number } }[] };
    const rad = (g.rot * Math.PI) / 180;
    const cos = Math.cos(rad), sin = Math.sin(rad);
    const wdx = p.x - g.start.x, wdy = p.y - g.start.y;
    let dx = wdx * cos + wdy * sin, dy = -wdx * sin + wdy * cos;
    if (g.n.id !== -1 && g.mode !== 'root' && g.n.parent != null) {
      const par = store.parentOf(g.n);
      if (par) {
        const pm = par.m as Mat;
        const s = Math.hypot(pm[0], pm[1]) || 1;
        dx /= s;
        dy /= s;
      }
    }
    const hx = [-1, 0, 1, 1, 1, 0, -1, -1][g.handle];
    const hy = [-1, -1, -1, 0, 1, 1, 1, 0][g.handle];
    const { x, y, w, h } = g.box;
    let nw = w + hx * dx * (this.alt ? 2 : 1);
    let nh = h + hy * dy * (this.alt ? 2 : 1);
    if (this.shift && w > 0 && h > 0) {
      const ratio = w / h;
      if (hx !== 0 && hy !== 0) {
        if (Math.abs(nw / w) > Math.abs(nh / h)) nh = nw / ratio;
        else nw = nh * ratio;
      } else if (hx !== 0) nh = nw / ratio;
      else nw = nh * ratio;
    }
    nw = Math.max(1, Math.round(nw));
    nh = Math.max(1, Math.round(nh));
    if (hx === 0 && !this.shift) nw = w;
    if (hy === 0 && !this.shift) nh = h;
    let ax: number, ay: number;
    if (this.alt) {
      ax = 0.5;
      ay = 0.5;
    } else {
      ax = hx === -1 ? 1 : hx === 1 ? 0 : 0.5;
      ay = hy === -1 ? 1 : hy === 1 ? 0 : 0.5;
    }
    const acx = (ax - 0.5) * w, acy = (ay - 0.5) * h;
    const ncx = (ax - 0.5) * nw, ncy = (ay - 0.5) * nh;
    const ddx = acx - ncx, ddy = acy - ncy;
    const cx0 = x + w / 2, cy0 = y + h / 2;
    const rcx = g.mode === 'root' ? ddx * cos - ddy * sin : ddx * cos - ddy * sin;
    const rcy = g.mode === 'root' ? ddx * sin + ddy * cos : ddx * sin + ddy * cos;
    const ncx0 = cx0 + rcx, ncy0 = cy0 + rcy;
    const nx = Math.round(ncx0 - nw / 2), ny = Math.round(ncy0 - nh / 2);
    if (g.group) {
      const sx = nw / w, sy = nh / h;
      const ops: Op[] = [];
      for (const it of g.group) {
        const r = nodeRect(it.n);
        const props: Record<string, string> = {
          w: fmtNum(Math.max(1, Math.round(it.n.w * sx))),
          h: fmtNum(Math.max(1, Math.round(it.n.h * sy))),
        };
        if (it.mode !== 'auto') {
          const ox = nx + (r.x - x) * sx - r.x, oy = ny + (r.y - y) * sy - r.y;
          props.x = fmtNum(Math.round(it.lp.x + ox));
          props.y = fmtNum(Math.round(it.lp.y + oy));
        }
        ops.push({ op: 'set', id: it.n.id, props });
      }
      store.apply(ops, { merge: g.merge });
      g.applied = true;
      return;
    }
    const props: Record<string, string> = {};
    if (nw !== w || hx !== 0) props.w = fmtNum(nw);
    if (nh !== h || hy !== 0) props.h = fmtNum(nh);
    if (g.mode !== 'auto') {
      if (nx !== Math.round(x)) props.x = fmtNum(nx);
      if (ny !== Math.round(y)) props.y = fmtNum(ny);
    }
    if (!Object.keys(props).length) return;
    const ref = g.n.sub ? { id: g.n.id, sub: g.n.sub } : { id: g.n.id };
    store.apply([{ op: 'set', ...ref, props } as Op], { merge: g.merge });
    g.applied = true;
  }

  private startRotate(p: Point): void {
    const n = store.selectedNodes.value[0];
    if (!n) return;
    const c = apply(n.m as Mat, n.w / 2, n.h / 2);
    const center = { x: c[0], y: c[1] };
    this.g = { kind: 'rotate', n, center, a0: Math.atan2(p.y - center.y, p.x - center.x), r0: rotationOf(n.m as Mat), merge: `rotate-${++gestureSeq}`, applied: false };
    store.interacting.value = 'rotate';
    this.updateCursor();
  }

  private dragRotate(p: Point): void {
    const g = this.g as RotateGesture;
    const a = Math.atan2(p.y - g.center.y, p.x - g.center.x);
    let deg = g.r0 + ((a - g.a0) * 180) / Math.PI;
    deg = ((deg % 360) + 540) % 360 - 180;
    deg = this.shift ? Math.round(deg / 15) * 15 : Math.round(deg);
    if (deg === -180) deg = 180;
    store.apply([{ op: 'set', id: g.n.id, props: { rotate: deg === 0 ? null : fmtNum(deg) } }], { merge: g.merge });
    g.applied = true;
  }

  private marquee(p: Point): void {
    const g = this.g as Extract<Gesture, { kind: 'marquee' }>;
    g.cur = p;
    const r = { x: Math.min(g.start.x, p.x), y: Math.min(g.start.y, p.y), w: Math.abs(p.x - g.start.x), h: Math.abs(p.y - g.start.y) };
    const tree = store.tree.value;
    if (!tree) return;
    let cands: RNode[];
    let full = false;
    if (g.scope) cands = store.childrenOf(store.index.value.get(g.scope) ?? null);
    else {
      cands = store.childrenOf(null);
      full = true;
    }
    const hits = cands.filter((n) => {
      if (!n.visible || n.locked) return false;
      const b = nodeRect(n);
      if (full && (n.kind === 'screen' || n.kind === 'frame')) return b.x >= r.x && b.y >= r.y && b.x + b.w <= r.x + r.w && b.y + b.h <= r.y + r.h;
      return b.x < r.x + r.w && r.x < b.x + b.w && b.y < r.y + r.h && r.y < b.y + b.h;
    });
    const next = g.add ? [...g.base] : [];
    for (const h of hits) if (!next.some((s) => sameRef(s, h))) next.push({ id: h.id, sub: h.sub ?? null });
    const cur = store.selection.value;
    if (cur.length !== next.length || cur.some((c, i) => !sameRef(c, next[i]))) store.selection.value = next;
  }

  nudge(dx: number, dy: number): void {
    const items = this.topItems();
    if (!items.length) return;
    const ops: Op[] = [];
    for (const n of items) {
      const { mode, parent } = this.modeOf(n);
      if (mode === 'auto' && parent) {
        const dir = parent.layout?.dir;
        const step = dir === 'row' ? Math.sign(dx) : Math.sign(dy);
        if (!step) continue;
        const sibs = store.childrenOf(parent);
        const i = sibs.findIndex((s) => sameRef(s, n));
        const j = Math.max(0, Math.min(sibs.length - 1, i + step));
        if (i !== j) ops.push({ op: 'move', id: n.id, parent: parent.id, index: j });
        continue;
      }
      const lp = this.localPos(n, parent);
      ops.push({ op: 'set', id: n.id, props: { x: fmtNum(Math.round(lp.x + dx)), y: fmtNum(Math.round(lp.y + dy)) } });
    }
    if (ops.length) store.apply(ops, { merge: `nudge-${Math.floor(Date.now() / 800)}` });
  }

  private paint(ctx: CanvasRenderingContext2D): void {
    const g = this.g;
    const z = store.viewport.value.zoom;
    const S = (x: number, y: number) => store.toScreen({ x, y });
    if (g?.kind === 'marquee') {
      const a = S(g.start.x, g.start.y), b = S(g.cur.x, g.cur.y);
      ctx.fillStyle = 'rgba(13,153,255,0.08)';
      ctx.strokeStyle = BLUE;
      ctx.lineWidth = 1;
      const x = Math.min(a.x, b.x), y = Math.min(a.y, b.y), w = Math.abs(a.x - b.x), h = Math.abs(a.y - b.y);
      ctx.fillRect(x, y, w, h);
      ctx.strokeRect(Math.round(x) + 0.5, Math.round(y) + 0.5, Math.round(w), Math.round(h));
    }
    if (g?.kind === 'move') {
      ctx.lineWidth = 1;
      ctx.strokeStyle = RED;
      for (const gd of g.guides) {
        ctx.beginPath();
        if (gd.axis === 'x') {
          const a = S(gd.at, gd.from), b = S(gd.at, gd.to);
          ctx.moveTo(Math.round(a.x) + 0.5, a.y);
          ctx.lineTo(Math.round(b.x) + 0.5, b.y);
        } else {
          const a = S(gd.from, gd.at), b = S(gd.to, gd.at);
          ctx.moveTo(a.x, Math.round(a.y) + 0.5);
          ctx.lineTo(b.x, Math.round(b.y) + 0.5);
        }
        ctx.stroke();
      }
      for (const r of g.readouts) this.readout(ctx, r);
      if (g.reorder && g.ghost) {
        const s = g.ghost.s;
        const dx = g.cur.x - g.start.x, dy = g.cur.y - g.start.y;
        const o = S(g.ghost.ox + dx, g.ghost.oy + dy);
        ctx.globalAlpha = 0.85;
        ctx.drawImage(g.ghost.surface, o.x - z / s, o.y - z / s, (g.ghost.surface.width * z) / s, (g.ghost.surface.height * z) / s);
        ctx.globalAlpha = 1;
        const n = g.items[0].n;
        strokeQuad(ctx, quad({ m: [1, 0, 0, 1, n.m[4] + dx, n.m[5] + dy], w: n.w, h: n.h }), BLUE, 1);
      }
      if (g.line) {
        const a = S(g.line.x0, g.line.y0), b = S(g.line.x1, g.line.y1);
        ctx.strokeStyle = BLUE;
        ctx.lineWidth = 2;
        ctx.lineCap = 'round';
        ctx.beginPath();
        ctx.moveTo(a.x, a.y);
        ctx.lineTo(b.x, b.y);
        ctx.stroke();
      }
    }
    if (!g && this.alt && store.tool.value === 'move') this.paintMeasure(ctx);
    this.creator.paint(ctx);
  }

  private readout(ctx: CanvasRenderingContext2D, r: Readout): void {
    const a = store.toScreen({ x: r.x0, y: r.y0 }), b = store.toScreen({ x: r.x1, y: r.y1 });
    if (Math.hypot(b.x - a.x, b.y - a.y) < 2) return;
    ctx.strokeStyle = RED;
    ctx.lineWidth = 1;
    ctx.beginPath();
    const vertical = Math.abs(a.x - b.x) < 0.5;
    if (vertical) {
      const x = Math.round(a.x) + 0.5;
      ctx.moveTo(x, a.y);
      ctx.lineTo(x, b.y);
      ctx.moveTo(x - 3, a.y);
      ctx.lineTo(x + 3, a.y);
      ctx.moveTo(x - 3, b.y);
      ctx.lineTo(x + 3, b.y);
    } else {
      const y = Math.round(a.y) + 0.5;
      ctx.moveTo(a.x, y);
      ctx.lineTo(b.x, y);
      ctx.moveTo(a.x, y - 3);
      ctx.lineTo(a.x, y + 3);
      ctx.moveTo(b.x, y - 3);
      ctx.lineTo(b.x, y + 3);
    }
    ctx.stroke();
    const mx = (a.x + b.x) / 2, my = (a.y + b.y) / 2;
    pill(ctx, r.label, vertical ? mx + 4 + ctx.measureText(r.label).width / 2 + 5 : mx, vertical ? my - 8 : my + 4, RED);
  }

  private paintMeasure(ctx: CanvasRenderingContext2D): void {
    const sel = store.selectionBounds.value;
    if (!sel) return;
    const hov = store.hover.value;
    let target: Rect | null = null;
    if (hov && !store.isSelected(hov)) {
      const n = store.rnode(hov);
      if (n) target = nodeRect(n);
    }
    if (!target) {
      const s = store.selectedNodes.value[0];
      const p = s ? store.parentOf(s) : undefined;
      if (p) target = nodeRect(p);
    }
    if (!target) return;
    const t = target;
    const sr = screenRect(t);
    ctx.strokeStyle = RED;
    ctx.lineWidth = 1;
    ctx.strokeRect(Math.round(sr.x) + 0.5, Math.round(sr.y) + 0.5, Math.round(sr.w), Math.round(sr.h));
    const s = sel;
    const out: Readout[] = [];
    const cy = Math.max(s.y, t.y) + (Math.min(s.y + s.h, t.y + t.h) - Math.max(s.y, t.y)) / 2;
    const cx = Math.max(s.x, t.x) + (Math.min(s.x + s.w, t.x + t.w) - Math.max(s.x, t.x)) / 2;
    const inside = s.x >= t.x && s.y >= t.y && s.x + s.w <= t.x + t.w && s.y + s.h <= t.y + t.h;
    const ycy = inside || (s.y < t.y + t.h && t.y < s.y + s.h) ? cy : s.y + s.h / 2;
    const xcx = inside || (s.x < t.x + t.w && t.x < s.x + s.w) ? cx : s.x + s.w / 2;
    if (inside) {
      out.push({ x0: t.x, y0: ycy, x1: s.x, y1: ycy, label: fmtNum(s.x - t.x) });
      out.push({ x0: s.x + s.w, y0: ycy, x1: t.x + t.w, y1: ycy, label: fmtNum(t.x + t.w - s.x - s.w) });
      out.push({ x0: xcx, y0: t.y, x1: xcx, y1: s.y, label: fmtNum(s.y - t.y) });
      out.push({ x0: xcx, y0: s.y + s.h, x1: xcx, y1: t.y + t.h, label: fmtNum(t.y + t.h - s.y - s.h) });
    } else {
      if (t.x >= s.x + s.w) out.push({ x0: s.x + s.w, y0: ycy, x1: t.x, y1: ycy, label: fmtNum(t.x - s.x - s.w) });
      if (t.x + t.w <= s.x) out.push({ x0: t.x + t.w, y0: ycy, x1: s.x, y1: ycy, label: fmtNum(s.x - t.x - t.w) });
      if (t.y >= s.y + s.h) out.push({ x0: xcx, y0: s.y + s.h, x1: xcx, y1: t.y, label: fmtNum(t.y - s.y - s.h) });
      if (t.y + t.h <= s.y) out.push({ x0: xcx, y0: t.y + t.h, x1: xcx, y1: s.y, label: fmtNum(s.y - t.y - t.h) });
    }
    for (const r of out) if (Math.abs(r.x1 - r.x0) + Math.abs(r.y1 - r.y0) > 0.01) this.readout(ctx, r);
  }

  runBatch(fn: () => void): void {
    batch(fn);
  }
}
