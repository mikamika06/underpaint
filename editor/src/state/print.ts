import type { AstNode } from './types';

export function quote(s: string): string {
  return `"${s.replace(/\\/g, '\\\\').replace(/"/g, '\\"').replace(/\n/g, '\\n').replace(/\t/g, '\\t')}"`;
}

export function needsQuote(v: string): boolean {
  return v === '' || v.startsWith('"') || v.includes(' //') || /[\s"]/.test(v);
}

export function quoteValue(v: string): string {
  return needsQuote(v) ? quote(v) : v;
}

export function printNode(n: AstNode, indent = 0): string {
  const pad = '  '.repeat(indent);
  const parts: string[] = [n.kind];
  if (n.name) parts.push(n.name);
  if (n.content != null) parts.push(quote(n.content));
  for (const [k, v] of n.props ?? []) parts.push(`${k}=${quoteValue(v)}`);
  let out = pad + parts.join(' ') + '\n';
  for (const c of n.children ?? []) out += printNode(c, indent + 1);
  return out;
}

export function findAst(root: unknown, id: number): AstNode | null {
  if (!root || typeof root !== 'object') return null;
  const o = root as Record<string, unknown>;
  if (o.id === id && typeof o.kind === 'string') return o as unknown as AstNode;
  for (const v of Object.values(o)) {
    if (Array.isArray(v)) {
      for (const it of v) {
        const r = findAst(it, id);
        if (r) return r;
      }
    } else if (v && typeof v === 'object') {
      const r = findAst(v, id);
      if (r) return r;
    }
  }
  return null;
}

export function dedent(text: string): string {
  const lines = text.replace(/\r\n/g, '\n').split('\n');
  const ind = Math.min(...lines.filter((l) => l.trim()).map((l) => l.match(/^ */)![0].length));
  return lines.map((l) => l.slice(Number.isFinite(ind) ? ind : 0)).join('\n').replace(/\n+$/, '');
}
