import { computed, signal } from '@preact/signals';
import { store, keyOf } from '../state/store';
import type { NodeInfo } from '../state/backend';
import type { Op, RNode, Selection } from '../state/types';
import type { Phase } from '../ui/NumberField';
import type { IconName } from '../ui/Icon';
import type { TokenColor } from '../ui/paint';
import { parseColor, toHex } from '../ui/color';

export interface TokenItem {
  name: string;
  values: string[];
}

export interface ComponentJson {
  name: string;
  params: [string, string][];
  root?: unknown;
  when?: { if: [string, string][] }[];
}

export interface DocJson {
  tokens?: { modes?: string[]; items?: TokenItem[] };
  styles?: { items?: { name: string; props: [string, string][] }[] };
  components?: ComponentJson[];
  pages?: { id: number; name: string; props?: [string, string][] }[];
  uses?: { path: string }[];
}

export const docJson = computed<DocJson | null>(() => {
  store.version.value;
  const d = store.doc as (typeof store.doc & { json?: () => DocJson | null }) | null;
  try {
    return d?.json?.() ?? null;
  } catch {
    return null;
  }
});

export const modes = computed<string[]>(() => docJson.value?.tokens?.modes ?? []);

export const tokenItems = computed<TokenItem[]>(() => docJson.value?.tokens?.items ?? []);

export function modeIndex(): number {
  const m = store.mode.value;
  const i = m ? modes.value.indexOf(m) : 0;
  return i < 0 ? 0 : i;
}

export const tokenMap = computed<Map<string, string>>(() => {
  const i = modeIndex();
  const map = new Map<string, string>();
  for (const t of tokenItems.value) map.set(t.name, t.values[i] ?? t.values[0] ?? '');
  return map;
});

export function resolveValue(v: string, depth = 0): string {
  if (!v.startsWith('$') || depth > 8) return v;
  const t = tokenMap.value.get(v.slice(1));
  return t == null ? v : resolveValue(t, depth + 1);
}

export function resolveColor(v: string): string {
  const r = resolveValue(v);
  const c = parseColor(r);
  return c ? toHex(c) : r;
}

export const colorTokens = computed<TokenColor[]>(() =>
  tokenItems.value
    .filter((t) => parseColor(resolveValue(t.values[0] ?? '')))
    .map((t) => ({ name: t.name, value: resolveColor(`$${t.name}`) })),
);

export const numberTokens = computed<{ name: string; value: string }[]>(() =>
  tokenItems.value.filter((t) => /^-?\d+(\.\d+)?$/.test(resolveValue(t.values[0] ?? ''))).map((t) => ({ name: t.name, value: resolveValue(`$${t.name}`) })),
);

export const components = computed<ComponentJson[]>(() => docJson.value?.components ?? []);

export function hexOf(c: string): string {
  const p = parseColor(c.length === 9 && c.startsWith('#') ? c : c);
  return p ? toHex(p) : c;
}

export const docColors = computed<string[]>(() => {
  const t = store.tree.value;
  const seen = new Map<string, number>();
  const bump = (c: string) => seen.set(c, (seen.get(c) ?? 0) + 1);
  for (const n of t?.nodes ?? []) {
    for (const f of n.fills) if (f.t === 'solid') bump(hexOf(f.c));
    for (const s of n.strokes) if (s.paint.t === 'solid') bump(hexOf(s.paint.c));
    for (const r of n.text?.runs ?? []) bump(hexOf(r.c));
  }
  const tokenHex = new Map<string, string>();
  for (const ct of colorTokens.value) if (!tokenHex.has(ct.value)) tokenHex.set(ct.value, `$${ct.name}`);
  return [...seen.entries()]
    .sort((a, b) => b[1] - a[1])
    .map(([c]) => tokenHex.get(c) ?? c)
    .filter((c, i, a) => a.indexOf(c) === i)
    .slice(0, 24);
});

export interface Target {
  ref: Selection;
  info: NodeInfo | null;
  rn: RNode | undefined;
}

export const targets = computed<Target[]>(() => {
  store.version.value;
  return store.selection.value.map((ref) => ({
    ref,
    info: store.node(ref.id, ref.sub),
    rn: store.index.value.get(keyOf(ref)),
  }));
});

function overridePrefix(sub: string | null): string | null {
  return sub ? sub.replace(/\//g, '.') + '.' : null;
}

export function propOf(t: Target, key: string): string | null {
  const props = t.info?.props ?? [];
  const pre = overridePrefix(t.ref.sub);
  const k = pre ? pre + key : key;
  for (let i = props.length - 1; i >= 0; i--) if (props[i][0] === k) return props[i][1];
  if (key === 'content' && !pre) return t.info?.content ?? null;
  return null;
}

export function common<T>(list: Target[], get: (t: Target) => T): T | 'mixed' | null {
  if (!list.length) return null;
  const first = get(list[0]);
  for (let i = 1; i < list.length; i++) {
    const v = get(list[i]);
    if (JSON.stringify(v) !== JSON.stringify(first)) return 'mixed';
  }
  return first;
}

export function commonProp(list: Target[], key: string): string | null | 'mixed' {
  return common(list, (t) => propOf(t, key));
}

let gesture: { key: string; field: string } | null = null;
let seq = 0;

export function mergeKey(field: string, phase: Phase | undefined): string | null {
  if (phase === 'live') {
    if (!gesture || gesture.field !== field) gesture = { key: `panel:${field}:${++seq}`, field };
    return gesture.key;
  }
  if (phase === 'commit' && gesture && gesture.field === field) {
    const k = gesture.key;
    gesture = null;
    return k;
  }
  return null;
}

export function setOps(list: Target[], props: Record<string, string | null> | ((t: Target) => Record<string, string | null> | null)): Op[] {
  const ops: Op[] = [];
  for (const t of list) {
    const p = typeof props === 'function' ? props(t) : props;
    if (!p || !Object.keys(p).length) continue;
    ops.push(t.ref.sub ? ({ op: 'set', id: t.ref.id, sub: t.ref.sub, props: p } as Op) : { op: 'set', id: t.ref.id, props: p });
  }
  return ops;
}

export function setProps(
  list: Target[],
  props: Record<string, string | null> | ((t: Target) => Record<string, string | null> | null),
  phase?: Phase,
  field?: string,
): void {
  const ops = setOps(list, props);
  if (!ops.length) return;
  const merge = mergeKey(field ?? (typeof props === 'function' ? 'fn' : Object.keys(props).join(',')), phase);
  store.apply(ops, { merge });
}

export function num(v: string | null | undefined): number | null {
  if (v == null) return null;
  const n = parseFloat(v);
  return Number.isFinite(n) && /^-?[\d.]+(e-?\d+)?$/.test(v.trim()) ? n : null;
}

export function fmt(n: number): string {
  const r = Math.round(n * 100) / 100;
  return Object.is(r, -0) ? '0' : String(r);
}

const KIND_ICON: Record<string, IconName> = {
  screen: 'frame',
  frame: 'frame',
  row: 'columns-3',
  col: 'rows-3',
  stack: 'layers-2',
  grid: 'layout-grid',
  free: 'square-dashed',
  rect: 'square',
  ellipse: 'circle',
  line: 'minus',
  polygon: 'hexagon',
  star: 'star',
  path: 'spline',
  text: 'type',
  span: 'type',
  image: 'image',
  icon: 'smile',
  chart: 'chart-column',
  divider: 'separator-horizontal',
  spacer: 'move-horizontal',
  slot: 'square-dashed-bottom',
  page: 'file',
};

export function kindIcon(n: { kind: string; component?: string | null; instance?: unknown; layout?: { dir: string } | null }): IconName {
  if (n.component) return 'component';
  if (n.instance) return 'diamond';
  if (n.kind === 'frame' && n.layout) {
    if (n.layout.dir === 'row') return 'columns-3';
    if (n.layout.dir === 'col') return 'rows-3';
    if (n.layout.dir === 'stack') return 'layers-2';
    if (n.layout.dir === 'grid') return 'layout-grid';
  }
  if (/^[A-Z]/.test(n.kind)) return 'diamond';
  return KIND_ICON[n.kind] ?? 'square';
}

export function kindLabel(kind: string): string {
  const map: Record<string, string> = {
    screen: 'Screen',
    frame: 'Frame',
    row: 'Auto layout',
    col: 'Auto layout',
    stack: 'Stack',
    grid: 'Grid',
    free: 'Frame',
    rect: 'Rectangle',
    ellipse: 'Ellipse',
    line: 'Line',
    polygon: 'Polygon',
    star: 'Star',
    path: 'Vector',
    text: 'Text',
    image: 'Image',
    icon: 'Icon',
    chart: 'Chart',
    divider: 'Divider',
    spacer: 'Spacer',
    slot: 'Slot',
  };
  return map[kind] ?? (/^[A-Z]/.test(kind) ? 'Instance' : kind);
}

export function displayName(n: { name: string | null; kind: string; instance?: { of: string } | null; component?: string | null; text?: unknown }, content?: string | null): string {
  if (n.name) return n.name;
  if (n.component) return n.component;
  if (n.instance) return n.instance.of;
  if (content) return content.length > 40 ? content.slice(0, 40) + '…' : content;
  return kindLabel(n.kind);
}

export const rightTab = signal<'design' | 'code' | 'checks'>('design');
export const leftTab = signal<'layers' | 'assets'>('layers');
export const showRight = signal(true);
export const showLeft = signal(true);
