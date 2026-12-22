import type { AstNode } from './types';

export function quoteValue(v: string): string {
  if (v !== '' && /^[^\s"]+$/.test(v)) return v;
  return `"${v.replace(/\\/g, '\\\\').replace(/"/g, '\\"').replace(/\n/g, '\\n')}"`;
}

export function printNode(n: AstNode, indent = 0): string {
  const pad = '  '.repeat(indent);
  const parts: string[] = [n.kind];
  if (n.name) parts.push(n.name);
  if (n.content != null) parts.push(`"${n.content.replace(/\\/g, '\\\\').replace(/"/g, '\\"').replace(/\n/g, '\\n')}"`);
  for (const [k, v] of n.props ?? []) parts.push(`${k}=${quoteValue(v)}`);
  let out = pad + parts.join(' ') + '\n';
  for (const c of n.children ?? []) out += printNode(c, indent + 1);
  return out;
}

export function dedent(text: string): string {
  const lines = text.replace(/\r\n/g, '\n').split('\n');
  const ind = Math.min(...lines.filter((l) => l.trim()).map((l) => l.match(/^ */)![0].length));
  return lines.map((l) => l.slice(Number.isFinite(ind) ? ind : 0)).join('\n').replace(/\n+$/, '');
}
