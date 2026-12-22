import { effect } from '@preact/signals';
import { store, keyOf } from '../state/store';
import type { RNode, RenderTree, Viewport } from '../state/types';
import { Renderer, indexTree, type Ctx } from './renderer';
import { FrameCache, frameSig, subtreeNodes, MAX_BITMAP_PX } from './frames';
import { type R, boundsOf, intersects } from './geom';

export interface OverlayPainter {
  (ctx: CanvasRenderingContext2D, view: CanvasView): void;
}

export interface FrameStat {
  t: number;
  ms: number;
  mode: string;
}

const SETTLE_MS = 140;
const SLICE_MS = 10;

export class CanvasView {
  content: HTMLCanvasElement;
  overlay: HTMLCanvasElement;
  cctx: CanvasRenderingContext2D;
  octx: CanvasRenderingContext2D;
  dpr = 1;
  cssW = 0;
  cssH = 0;
  frames = new FrameCache();
  hidden = new Set<string>();
  anim = new Map<string, { a: number; dy: number }>();
  painters: OverlayPainter[] = [];
  moving = false;
  lastMove = 0;
  stats: FrameStat[] = [];
  recording = false;
  private raf = 0;
  private wantContent = true;
  private wantOverlay = true;
  private lastView: Viewport | null = null;
  private pendingSharp = false;
  private disposers: (() => void)[] = [];
  private animTarget: { from: Viewport; to: Viewport; t0: number; dur: number } | null = null;

  constructor(public host: HTMLElement, public renderer: Renderer) {
    this.content = document.createElement('canvas');
    this.overlay = document.createElement('canvas');
    for (const c of [this.content, this.overlay]) {
      c.style.position = 'absolute';
      c.style.inset = '0';
      c.style.width = '100%';
      c.style.height = '100%';
      c.style.display = 'block';
      host.appendChild(c);
    }
    this.content.className = 'up-content';
    this.overlay.className = 'up-overlay';
    this.overlay.style.pointerEvents = 'none';
    this.cctx = this.content.getContext('2d', { alpha: false })!;
    this.octx = this.overlay.getContext('2d')!;
    const ro = new ResizeObserver(() => this.resize());
    ro.observe(host);
    this.disposers.push(() => ro.disconnect());
    const mq = () => {
      const m = matchMedia(`(resolution: ${window.devicePixelRatio}dppx)`);
      const fn = () => {
        this.resize();
        mq();
      };
      m.addEventListener('change', fn, { once: true });
    };
    mq();
    this.resize();
    this.disposers.push(
      effect(() => {
        const v = store.viewport.value;
        const lv = this.lastView;
        this.lastView = v;
        if (lv && (lv.x !== v.x || lv.y !== v.y || lv.zoom !== v.zoom)) this.markMoving();
        this.request();
      }),
      effect(() => {
        store.tree.value;
        this.request();
      }),
      effect(() => {
        store.selection.value;
        store.hover.value;
        store.activeDefect.value;
        store.tool.value;
        this.requestOverlay();
      }),
    );
    this.disposers.push(this.renderer.images.onLoad(() => {
      this.frames.epoch++;
      this.request();
    }));
    this.disposers.push(store.on('zoom-to', (e) => this.animateTo(store.viewportFor(e.rect, e.padding, e.maxZoom), e.animate)));
  }

  dispose(): void {
    cancelAnimationFrame(this.raf);
    for (const d of this.disposers) d();
    this.content.remove();
    this.overlay.remove();
  }

  resize(): void {
    const r = this.host.getBoundingClientRect();
    this.dpr = Math.max(1, window.devicePixelRatio || 1);
    this.cssW = Math.max(1, Math.round(r.width));
    this.cssH = Math.max(1, Math.round(r.height));
    const w = Math.round(this.cssW * this.dpr), h = Math.round(this.cssH * this.dpr);
    if (this.content.width !== w || this.content.height !== h) {
      this.content.width = w;
      this.content.height = h;
      this.overlay.width = w;
      this.overlay.height = h;
    }
    store.canvasSize.value = { w: this.cssW, h: this.cssH };
    this.request();
  }

  markMoving(): void {
    this.moving = true;
    this.lastMove = performance.now();
  }

  request(): void {
    this.wantContent = true;
    this.wantOverlay = true;
    this.schedule();
  }

  requestOverlay(): void {
    this.wantOverlay = true;
    this.schedule();
  }

  private schedule(): void {
    if (!this.raf) this.raf = requestAnimationFrame((t) => this.tick(t));
  }

  animateTo(to: Viewport, animate = true): void {
    if (!animate) {
      this.animTarget = null;
      store.setViewport(to);
      return;
    }
    this.animTarget = { from: { ...store.viewport.value }, to, t0: performance.now(), dur: 320 };
    this.schedule();
  }

  get scale(): number {
    return store.viewport.value.zoom * this.dpr;
  }

  base(): [number, number, number, number, number, number] {
    const v = store.viewport.value;
    const s = v.zoom * this.dpr;
    return [s, 0, 0, s, -v.x * s, -v.y * s];
  }

  private stepAnim(now: number): void {
    const a = this.animTarget;
    if (!a) return;
    const t = Math.min(1, (now - a.t0) / a.dur);
    const e = 1 - Math.pow(1 - t, 3);
    const lz0 = Math.log(a.from.zoom), lz1 = Math.log(a.to.zoom);
    const z = Math.exp(lz0 + (lz1 - lz0) * e);
    const { w, h } = store.canvasSize.value;
    const c0x = a.from.x + w / 2 / a.from.zoom, c0y = a.from.y + h / 2 / a.from.zoom;
    const c1x = a.to.x + w / 2 / a.to.zoom, c1y = a.to.y + h / 2 / a.to.zoom;
    const cx = c0x + (c1x - c0x) * e, cy = c0y + (c1y - c0y) * e;
    if (t >= 1) {
      this.animTarget = null;
      store.setViewport(a.to);
    } else store.setViewport({ x: cx - w / 2 / z, y: cy - h / 2 / z, zoom: z });
  }

  private tick(now: number): void {
    this.raf = 0;
    this.stepAnim(now);
    let again = !!this.animTarget || this.anim.size > 0;
    if (this.moving && now - this.lastMove > SETTLE_MS && !this.animTarget && !store.interacting.value) {
      this.moving = false;
      this.snapViewport();
      this.pendingSharp = true;
      this.wantContent = true;
    }
    if (this.moving) again = true;
    if (this.wantContent || this.pendingSharp || this.anim.size) {
      const t0 = performance.now();
      this.wantContent = false;
      const mode = this.drawContent(now);
      const ms = performance.now() - t0;
      if (this.recording) this.stats.push({ t: now, ms, mode });
      if (this.pendingSharp) again = true;
    }
    if (this.wantOverlay) {
      this.wantOverlay = false;
      this.drawOverlay();
    }
    if (again) this.schedule();
  }

  private snapViewport(): void {
    const v = store.viewport.value;
    const s = v.zoom * this.dpr;
    const x = Math.round(v.x * s) / s, y = Math.round(v.y * s) / s;
    if (x !== v.x || y !== v.y) {
      this.lastView = { x, y, zoom: v.zoom };
      store.viewport.value = { x, y, zoom: v.zoom };
    }
  }

  viewRect(): R {
    return { x: 0, y: 0, w: this.content.width, h: this.content.height };
  }

  pageViewRect(): R {
    const v = store.viewport.value;
    return { x: v.x, y: v.y, w: this.cssW / v.zoom, h: this.cssH / v.zoom };
  }

  private drawContent(now: number): string {
    const ctx = this.cctx;
    const tree = store.tree.value;
    const W = this.content.width, H = this.content.height;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.globalAlpha = 1;
    ctx.globalCompositeOperation = 'source-over';
    ctx.fillStyle = tree?.bg ?? '#E9E9EC';
    ctx.fillRect(0, 0, W, H);
    if (!tree) {
      this.pendingSharp = false;
      return 'empty';
    }
    const ix = indexTree(tree);
    const v = store.viewport.value;
    const s = v.zoom * this.dpr;
    const base = this.base();
    const view = this.viewRect();
    const moving = this.moving || !!this.animTarget || store.interacting.value === 'pan' || store.interacting.value === 'zoom';
    const visible: { n: RNode; vb: R; d: number }[] = [];
    const cx = W / 2, cy = H / 2;
    for (const n of ix.roots) {
      if (!n.visible) continue;
      const vb = ix.vb.get(n)!;
      const dr = boundsOf(base, vb.x, vb.y, vb.w, vb.h);
      if (!intersects(dr, view)) continue;
      visible.push({ n, vb, d: Math.hypot(dr.x + dr.w / 2 - cx, dr.y + dr.h / 2 - cy) });
    }
    const hiddenBy = new Map<string, string>();
    if (this.hidden.size) {
      for (const k of this.hidden) {
        const r = store.topFrameOf(parseKey(k));
        if (r) hiddenBy.set(keyOf(r), (hiddenBy.get(keyOf(r)) ?? '') + k + ',');
      }
    }
    const animFrames = new Set<string>();
    if (this.anim.size) {
      for (const k of this.anim.keys()) {
        const r = store.topFrameOf(parseKey(k));
        if (r) animFrames.add(keyOf(r));
      }
    }
    const order = [...visible].sort((a, b) => a.d - b.d);
    const budgetEnd = performance.now() + (moving ? 6 : SLICE_MS);
    let stale = false;
    const ready = new Set<RNode>();
    for (const { n, vb } of order) {
      const k = keyOf(n);
      if (animFrames.has(k)) continue;
      const sig = frameSig(tree, n) + (hiddenBy.get(k) ?? '');
      const fits = this.frames.fits(vb, s);
      if (!fits) {
        if (moving && !this.frames.get(k)) {
          const cs = Math.sqrt((MAX_BITMAP_PX * 0.9) / Math.max(1, vb.w * vb.h));
          this.frames.render(this.renderer, tree, n, vb, cs, sig, this.hidden.size ? this.hidden : null);
        }
        continue;
      }
      if (this.frames.isFresh(k, sig, s)) {
        ready.add(n);
        continue;
      }
      const e = this.frames.get(k);
      const sameContent = e && e.sig === `${this.frames.epoch}|${sig}`;
      if (moving && sameContent) continue;
      if (performance.now() < budgetEnd || !e) {
        this.frames.render(this.renderer, tree, n, vb, s, sig, this.hidden.size ? this.hidden : null);
        ready.add(n);
      } else stale = true;
    }
    let mode = moving ? 'move' : 'rest';
    for (const { n, vb } of visible) {
      const k = keyOf(n);
      const e = this.frames.get(k);
      const fits = this.frames.fits(vb, s);
      if (animFrames.has(k) || (!fits && !moving) || (!fits && !e)) {
        ctx.save();
        ctx.beginPath();
        const dr = boundsOf(base, vb.x, vb.y, vb.w, vb.h);
        ctx.rect(dr.x, dr.y, dr.w, dr.h);
        ctx.clip();
        this.renderer.drawRoots(ctx as Ctx, tree, [n], base, { view, hidden: this.hidden.size ? this.hidden : null, anim: this.anim.size ? this.anim : null });
        ctx.restore();
        mode = 'direct';
        continue;
      }
      if (!e) continue;
      this.frames.touch(k);
      const f = s / e.s;
      const dx = e.ox * f - v.x * s, dy = e.oy * f - v.y * s;
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      if (Math.abs(f - 1) < 1e-9 && (moving || (Math.abs(dx - Math.round(dx)) < 1e-3 && Math.abs(dy - Math.round(dy)) < 1e-3))) {
        ctx.drawImage(e.surface, Math.round(dx), Math.round(dy));
      } else {
        ctx.imageSmoothingEnabled = true;
        ctx.imageSmoothingQuality = f > 1 ? 'low' : 'medium';
        ctx.drawImage(e.surface, dx, dy, e.w * f, e.h * f);
        if (!moving) stale = true;
      }
    }
    this.pendingSharp = !moving && stale;
    if (this.pendingSharp) this.wantContent = true;
    if (this.anim.size) this.stepLiveAnim(now);
    return mode;
  }

  private stepLiveAnim(now: number): void {
    for (const [k, a] of this.anim) {
      const st = (a as { a: number; dy: number; t0?: number; dur?: number; delay?: number });
      if (st.t0 == null) continue;
      const t = Math.min(1, Math.max(0, (now - st.t0 - (st.delay ?? 0)) / (st.dur ?? 300)));
      const e = 1 - Math.pow(1 - t, 3);
      a.a = e;
      a.dy = (1 - e) * 8;
      if (t >= 1) this.anim.delete(k);
    }
    this.wantContent = true;
    this.wantOverlay = true;
  }

  animateIn(keys: string[], total = 300): void {
    if (!keys.length) return;
    const now = performance.now();
    const n = keys.length;
    const per = Math.round(total * 0.6);
    const spread = Math.min(total - per, (n - 1) * 18);
    keys.forEach((k, i) => {
      const st = { a: 0, dy: 8, t0: now, dur: per, delay: n > 1 ? (spread * i) / (n - 1) : 0 };
      this.anim.set(k, st);
    });
    this.request();
  }

  drawOverlay(): void {
    const ctx = this.octx;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, this.overlay.width, this.overlay.height);
    ctx.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    for (const p of this.painters) {
      ctx.save();
      p(ctx, this);
      ctx.restore();
    }
  }

  nodesIn(n: RNode): RNode[] {
    const t = store.tree.value;
    return t ? subtreeNodes(t, n) : [];
  }

  tree(): RenderTree | null {
    return store.tree.value;
  }
}

export function parseKey(k: string): { id: number; sub: string | null } {
  const i = k.indexOf(':');
  return i < 0 ? { id: Number(k), sub: null } : { id: Number(k.slice(0, i)), sub: k.slice(i + 1) };
}
