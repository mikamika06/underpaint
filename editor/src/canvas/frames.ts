import type { RNode, RenderTree } from '../state/types';
import { keyOf } from '../state/store';
import { indexTree, type Renderer, type Ctx } from './renderer';
import type { R } from './geom';

export interface FrameBitmap {
  surface: OffscreenCanvas | HTMLCanvasElement;
  s: number;
  ox: number;
  oy: number;
  w: number;
  h: number;
  sig: string;
  used: number;
}

export const MAX_BITMAP_PX = 4096 * 4096;
const BUDGET_PX = 96e6;

const sigCache = new WeakMap<RenderTree, Map<RNode, string>>();

export function subtreeNodes(tree: RenderTree, root: RNode): RNode[] {
  const ix = indexTree(tree);
  const out: RNode[] = [];
  const walk = (n: RNode) => {
    out.push(n);
    const ks = ix.kids.get(keyOf(n));
    if (ks) for (const k of ks) walk(k);
  };
  walk(root);
  return out;
}

export function frameSig(tree: RenderTree, root: RNode): string {
  let m = sigCache.get(tree);
  if (!m) sigCache.set(tree, (m = new Map()));
  let s = m.get(root);
  if (s == null) {
    s = JSON.stringify(subtreeNodes(tree, root));
    m.set(root, s);
  }
  return s;
}

function surface(w: number, h: number): OffscreenCanvas | HTMLCanvasElement {
  if (typeof OffscreenCanvas !== 'undefined') return new OffscreenCanvas(w, h);
  const c = document.createElement('canvas');
  c.width = w;
  c.height = h;
  return c;
}

export class FrameCache {
  private map = new Map<string, FrameBitmap>();
  private clock = 0;
  epoch = 0;

  get(key: string): FrameBitmap | undefined {
    return this.map.get(key);
  }

  fits(vb: R, s: number): boolean {
    return vb.w * s * vb.h * s <= MAX_BITMAP_PX;
  }

  isFresh(key: string, sig: string, s: number): boolean {
    const e = this.map.get(key);
    return !!e && e.sig === `${this.epoch}|${sig}` && Math.abs(e.s - s) < 1e-6;
  }

  render(renderer: Renderer, tree: RenderTree, root: RNode, vb: R, s: number, sig: string, hidden: Set<string> | null): FrameBitmap | null {
    const ox = Math.floor(vb.x * s);
    const oy = Math.floor(vb.y * s);
    const w = Math.max(1, Math.ceil((vb.x + vb.w) * s) - ox);
    const h = Math.max(1, Math.ceil((vb.y + vb.h) * s) - oy);
    if (w * h > MAX_BITMAP_PX) return null;
    const key = keyOf(root);
    let e = this.map.get(key);
    let surf = e?.surface;
    if (!surf || surf.width !== w || surf.height !== h) surf = surface(w, h);
    const ctx = surf.getContext('2d') as Ctx;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, w, h);
    renderer.drawRoots(ctx, tree, [root], [s, 0, 0, s, -ox, -oy], { hidden });
    e = { surface: surf, s, ox, oy, w, h, sig: `${this.epoch}|${sig}`, used: ++this.clock };
    this.map.set(key, e);
    this.evict(key);
    return e;
  }

  touch(key: string): void {
    const e = this.map.get(key);
    if (e) e.used = ++this.clock;
  }

  drop(key: string): void {
    this.map.delete(key);
  }

  retain(keys: Set<string>): void {
    for (const k of [...this.map.keys()]) if (!keys.has(k)) this.map.delete(k);
  }

  clear(): void {
    this.map.clear();
  }

  private evict(keep: string): void {
    let total = 0;
    for (const e of this.map.values()) total += e.w * e.h;
    if (total <= BUDGET_PX) return;
    const list = [...this.map.entries()].filter(([k]) => k !== keep).sort((a, b) => a[1].used - b[1].used);
    for (const [k, e] of list) {
      if (total <= BUDGET_PX * 0.75) break;
      this.map.delete(k);
      total -= e.w * e.h;
    }
  }
}
