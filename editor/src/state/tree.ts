import type { RNode, RenderTree } from './types';

export const keyOf = (r: { id: number; sub?: string | null }): string => (r.sub ? `${r.id}:${r.sub}` : `${r.id}`);

export function parentKeyOf(n: RNode): string | null {
  if (n.pk !== undefined) return n.pk;
  if (n.sub) {
    const i = n.sub.lastIndexOf('/');
    return i < 0 ? `${n.id}` : `${n.id}:${n.sub.slice(0, i)}`;
  }
  return n.parent == null ? null : `${n.parent}`;
}

export function normalizeTree(t: RenderTree): RenderTree {
  const nodes = t.nodes;
  if (!nodes.length || nodes[0].pk !== undefined) return t;
  const byIndex = nodes.some((n) => n.end !== undefined);
  for (const n of nodes) {
    if (byIndex) {
      const p = n.parent == null ? null : nodes[n.parent];
      n.pk = p ? keyOf(p) : null;
      n.parent = p ? p.id : null;
    } else n.pk = parentKeyOf(n);
  }
  return t;
}
