import type { RNode, RenderTree } from './types';

export const keyOf = (r: { id: number; sub?: string | null }): string => (r.sub ? `${r.id}:${r.sub}` : `${r.id}`);

export function parentKeyOf(n: RNode): string | null {
  if (n.pk !== undefined) return n.pk;
  return null;
}

export function normalizeTree(t: RenderTree): RenderTree {
  const nodes = t.nodes;
  for (const n of nodes) {
    const p = n.parent == null ? null : nodes[n.parent];
    n.pk = p ? keyOf(p) : null;
  }
  return t;
}
