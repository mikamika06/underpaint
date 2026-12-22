import type { RNode, RenderTree } from '../state/types';
import { keyOf, type Point } from '../state/store';
import { indexTree, parentKeyOf } from './renderer';
import { apply, invert, type Mat } from './geom';

interface HitIndex {
  live: Map<RNode, boolean>;
  clips: Map<RNode, RNode[]>;
  inv: Map<RNode, Mat>;
}

const cache = new WeakMap<RenderTree, HitIndex>();

function hitIndex(tree: RenderTree): HitIndex {
  let h = cache.get(tree);
  if (h) return h;
  const ix = indexTree(tree);
  const live = new Map<RNode, boolean>();
  const clips = new Map<RNode, RNode[]>();
  for (const n of tree.nodes) {
    const pk = parentKeyOf(n);
    const p = pk == null ? undefined : ix.byKey.get(pk);
    const pl = p ? live.get(p) ?? true : true;
    live.set(n, pl && n.visible && !n.locked);
    const pc = p ? clips.get(p) ?? [] : [];
    clips.set(n, p && p.clip ? [...pc, p] : pc);
  }
  h = { live, clips, inv: new Map() };
  cache.set(tree, h);
  return h;
}

function inverse(h: HitIndex, n: RNode): Mat {
  let m = h.inv.get(n);
  if (!m) {
    m = invert(n.m as Mat);
    h.inv.set(n, m);
  }
  return m;
}

export function contains(n: RNode, p: Point, tol = 0, h?: HitIndex): boolean {
  const inv = h ? inverse(h, n) : invert(n.m as Mat);
  const [x, y] = apply(inv, p.x, p.y);
  const tx = n.w < tol * 2 ? tol : 0;
  const ty = n.h < tol * 2 ? tol : 0;
  return x >= -tx && y >= -ty && x <= n.w + tx && y <= n.h + ty;
}

export function hitList(tree: RenderTree, p: Point, tol = 0): RNode[] {
  const h = hitIndex(tree);
  const out: RNode[] = [];
  for (let i = tree.nodes.length - 1; i >= 0; i--) {
    const n = tree.nodes[i];
    if (!h.live.get(n)) continue;
    if (!contains(n, p, tol, h)) continue;
    let ok = true;
    for (const c of h.clips.get(n) ?? []) {
      if (!contains(c, p, 0, h)) {
        ok = false;
        break;
      }
    }
    if (ok) out.push(n);
  }
  return out;
}

export function hitDeepest(tree: RenderTree, p: Point, tol = 0): RNode | null {
  const h = hitIndex(tree);
  for (let i = tree.nodes.length - 1; i >= 0; i--) {
    const n = tree.nodes[i];
    if (!h.live.get(n)) continue;
    if (!contains(n, p, tol, h)) continue;
    let ok = true;
    for (const c of h.clips.get(n) ?? []) {
      if (!contains(c, p, 0, h)) {
        ok = false;
        break;
      }
    }
    if (ok) return n;
  }
  return null;
}

export function chainOf(tree: RenderTree, n: RNode): RNode[] {
  const ix = indexTree(tree);
  const out: RNode[] = [n];
  let k = parentKeyOf(n);
  while (k != null) {
    const p = ix.byKey.get(k);
    if (!p) break;
    out.push(p);
    k = parentKeyOf(p);
  }
  return out;
}

export function isLive(tree: RenderTree, n: RNode): boolean {
  return hitIndex(tree).live.get(n) ?? false;
}

export function pickTarget(tree: RenderTree, deepest: RNode, selection: { id: number; sub: string | null }[], deep: boolean): RNode {
  const chain = chainOf(tree, deepest);
  if (deep) return chain[0];
  const ix = indexTree(tree);
  const selParents = new Set<string>();
  for (const s of selection) {
    const sn = ix.byKey.get(keyOf(s));
    const pk = sn ? parentKeyOf(sn) : null;
    if (pk != null) selParents.add(pk);
  }
  for (const n of chain) {
    const pk = parentKeyOf(n);
    if (pk != null && selParents.has(pk)) return n;
  }
  const outer = chain.filter((n) => n.sub == null);
  if (outer.length >= 2) return outer[outer.length - 2];
  return outer[outer.length - 1] ?? chain[chain.length - 1];
}

export function deeperTarget(tree: RenderTree, deepest: RNode, current: RNode): RNode | null {
  const chain = chainOf(tree, deepest);
  const i = chain.findIndex((n) => n.id === current.id && (n.sub ?? null) === (current.sub ?? null));
  if (i > 0) return chain[i - 1];
  return null;
}
