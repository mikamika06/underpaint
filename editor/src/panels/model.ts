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
  kit?: boolean;
}

export interface StyleItem {
  name: string;
  props: [string, string][];
  kit?: boolean;
}

export interface ComponentJson {
  name: string;
  params: [string, string][];
  root?: unknown;
  when?: { if: [string, string][] }[];
  kit?: boolean;
}

export interface DocJson {
  tokens?: { modes?: string[]; items?: TokenItem[] };
  styles?: { items?: StyleItem[] };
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

export const kitLibrary = computed<DocJson | null>(() => {
  store.version.value;
  try {
    return (store.doc?.library?.() as DocJson | undefined) ?? null;
  } catch {
    return null;
  }
});

function withKit<T extends { kit?: boolean }>(own: T[] | undefined, kit: T[] | undefined): T[] {
  return [...(own ?? []), ...(kit ?? []).map((x) => ({ ...x, kit: true }))];
}

export const modes = computed<string[]>(() => {
  const shared = kitLibrary.value?.tokens?.modes ?? [];
  return shared.length ? shared : (docJson.value?.tokens?.modes ?? []);
});

export const tokenItems = computed<TokenItem[]>(() => withKit(docJson.value?.tokens?.items, kitLibrary.value?.tokens?.items));

export const styleItems = computed<StyleItem[]>(() => withKit(docJson.value?.styles?.items, kitLibrary.value?.styles?.items));

export function modeIndex(): number {
  const m = store.mode.value;
  const i = m ? modes.value.indexOf(m) : 0;
  return i < 0 ? 0 : i;
}

const ownModes = computed<Map<number, number>>(() => {
  const map = new Map<number, number>();
  const ms = modes.value;
  const walk = (x: unknown) => {
    if (Array.isArray(x)) x.forEach(walk);
    if (!x || typeof x !== 'object' || Array.isArray(x)) return;
    const n = x as { id?: number; props?: [string, string][]; children?: unknown };
    const m = Array.isArray(n.props) ? n.props.find(([k]) => k === 'mode')?.[1] : undefined;
    if (n.id != null && m != null) map.set(n.id, Math.max(0, ms.indexOf(m)));
    walk(n.children);
  };
  walk(docJson.value?.pages);
  return map;
});

const viewMode = computed<number>(() => {
  store.version.value;
  let ref: Selection | null = store.selection.value[0] ?? null;
  while (ref) {
    const i = ownModes.value.get(ref.id);
    if (i != null) return i;
    const p = store.parentOf(ref);
    ref = p ? { id: p.id, sub: p.sub } : null;
  }
  return modeIndex();
});

export function resolveValue(v: string, mode = viewMode.value, depth = 0): string {
  if (!v.startsWith('$') || depth > 8) return v;
  const t = tokenItems.value.find((x) => x.name === v.slice(1));
  return t == null ? v : resolveValue(t.values[mode] ?? t.values[0] ?? '', mode, depth + 1);
}

export function resolveColor(v: string, mode = viewMode.value): string {
  const r = resolveValue(v, mode);
  const c = parseColor(r);
  return c ? toHex(c) : r;
}

export const colorTokens = computed<TokenColor[]>(() =>
  tokenItems.value
    .filter((t) => parseColor(resolveValue(t.values[0] ?? '')))
    .map((t) => ({ name: t.name, value: resolveColor(`$${t.name}`), kit: t.kit })),
);

export const numberTokens = computed<{ name: string; value: string }[]>(() =>
  tokenItems.value.filter((t) => /^-?\d+(\.\d+)?$/.test(resolveValue(t.values[0] ?? ''))).map((t) => ({ name: t.name, value: resolveValue(`$${t.name}`) })),
);

export const components = computed<ComponentJson[]>(() => withKit(docJson.value?.components, kitLibrary.value?.components));

export function hexOf(c: string): string {
  const p = parseColor(c.length === 9 && c.startsWith('#') ? c : c);
  return p ? toHex(p) : c;
}

export interface PageColor {
  value: string;
  hex: string;
  kit: boolean;
}

const usedTokens = computed<Set<string>>(() => new Set(JSON.stringify(docJson.value?.pages ?? []).match(/\$[A-Za-z][\w.]*/g) ?? []));

export const pageColors = computed<PageColor[]>(() => {
  const t = store.tree.value;
  const seen = new Map<string, { hex: string; mode: number; n: number }>();
  const inherited: number[] = [];
  const base = modeIndex();
  const nodes = t?.nodes ?? [];
  nodes.forEach((n, i) => {
    const mode = (n.sub ? undefined : ownModes.value.get(n.id)) ?? (n.parent == null ? base : inherited[n.parent]);
    inherited[i] = mode;
    const bump = (c: string) => {
      const hex = hexOf(c);
      const key = `${hex}:${mode}`;
      const hit = seen.get(key);
      if (hit) hit.n++;
      else seen.set(key, { hex, mode, n: 1 });
    };
    for (const f of n.fills) if (f.t === 'solid') bump(f.c);
    for (const s of n.strokes) if (s.paint.t === 'solid') bump(s.paint.c);
    for (const r of n.text?.runs ?? []) bump(r.c);
  });
  const used = usedTokens.value;
  const ranked = [...colorTokens.value].sort((a, b) => Number(used.has(`$${b.name}`)) - Number(used.has(`$${a.name}`)));
  const out = new Map<string, PageColor>();
  for (const c of [...seen.values()].sort((a, b) => b.n - a.n)) {
    const tok = ranked.find((x) => resolveColor(`$${x.name}`, c.mode) === c.hex);
    const value = tok ? `$${tok.name}` : c.hex;
    const key = `${value}:${c.hex}`;
    if (!out.has(key)) out.set(key, { value, hex: c.hex, kit: !!tok?.kit });
  }
  return [...out.values()].slice(0, 24);
});

export const docColors = computed<string[]>(() => [...new Set(pageColors.value.map((c) => c.value))]);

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
