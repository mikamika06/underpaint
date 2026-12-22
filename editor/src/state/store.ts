import { signal, computed, batch } from '@preact/signals';
import type { Op, RenderTree, RNode, Selection, Tool, Viewport, Defect } from './types';
import type { CoreApi, CoreDoc, PageInfo, ApplyResult, NodeInfo, ExportResult } from './backend';
import { keyOf, parentKeyOf, normalizeTree } from './tree';

export type Flow = 'row' | 'col' | 'free' | null;
const FREE_KINDS = new Set(['free', 'stack', 'zstack', 'layers', 'overlay']);
const FREE_DIRS = new Set(['none', 'free', 'stack', 'z']);
const ABS_KEYS = new Set(['x', 'y', 'left', 'top', 'right', 'bottom']);
const ABS_POS = new Set(['abs', 'absolute', 'fixed']);

export type Rect = { x: number; y: number; w: number; h: number };
export type Point = { x: number; y: number };
export type Ref = { id: number; sub?: string | null };

export interface DocEntry {
  key: string;
  name: string;
  path: string | null;
  doc: CoreDoc;
  pages: PageInfo[];
  savedText: string;
}

export interface Action {
  id: string;
  label: string;
  group?: string;
  shortcut?: string;
  run: () => void;
  enabled?: () => boolean;
}

export interface LiveState {
  mode: 'static' | 'served';
  connected: boolean;
  agentEditing: boolean;
  lastBy: 'agent' | 'editor' | null;
  lastAt: number;
  saving: boolean;
}

export interface StoreEvents {
  applied: { ops: Op[]; changed: number[]; merge: string | null };
  undo: { ok: boolean };
  redo: { ok: boolean };
  replaced: { added: number[]; removed: number[]; by: 'agent' | 'editor' | 'file' };
  tree: RenderTree | null;
  opened: { key: string };
  saved: { key: string; text: string };
  error: { message: string; errors?: unknown[] };
  'zoom-to': { rect: Rect; padding: number; animate: boolean; maxZoom: number };
  'edit-text': Ref;
  'flash': Ref[];
}

type Handler<T> = (payload: T) => void;

export const MIN_ZOOM = 0.02;
export const MAX_ZOOM = 256;

export { keyOf };
export const sameRef = (a: Ref, b: Ref): boolean => a.id === b.id && (a.sub ?? null) === (b.sub ?? null);
export const clampZoom = (z: number): number => Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, z));

export function nodeRect(n: RNode): Rect {
  const [a, b, c, d, e, f] = n.m;
  const xs = [e, a * n.w + e, c * n.h + e, a * n.w + c * n.h + e];
  const ys = [f, b * n.w + f, d * n.h + f, b * n.w + d * n.h + f];
  const x0 = Math.min(...xs), y0 = Math.min(...ys);
  return { x: x0, y: y0, w: Math.max(...xs) - x0, h: Math.max(...ys) - y0 };
}

export function unionRect(rs: Rect[]): Rect | null {
  if (!rs.length) return null;
  let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
  for (const r of rs) {
    x0 = Math.min(x0, r.x);
    y0 = Math.min(y0, r.y);
    x1 = Math.max(x1, r.x + r.w);
    y1 = Math.max(y1, r.y + r.h);
  }
  return { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
}

class Store {
  core = signal<CoreApi | null>(null);
  docs = signal<DocEntry[]>([]);
  activeKey = signal<string | null>(null);
  page = signal<number | null>(null);
  mode = signal<string | null>(null);
  tree = signal<RenderTree | null>(null);
  version = signal(0);
  selection = signal<Selection[]>([]);
  hover = signal<Selection | null>(null);
  tool = signal<Tool>('move');
  viewport = signal<Viewport>({ x: -40, y: -40, zoom: 1 });
  canvasSize = signal<{ w: number; h: number }>({ w: 800, h: 600 });
  canUndo = signal(false);
  canRedo = signal(false);
  editingText = signal<Ref | null>(null);
  defects = signal<Defect[]>([]);
  activeDefect = signal<string | null>(null);
  errors = signal<{ message: string; line?: number }[]>([]);
  live = signal<LiveState>({ mode: 'static', connected: false, agentEditing: false, lastBy: null, lastAt: 0, saving: false });
  actions = signal<Action[]>([]);
  files = signal<string[]>([]);
  demos = signal<{ name: string; title: string; path: string }[]>([]);
  interacting = signal<null | 'pan' | 'zoom' | 'move' | 'resize' | 'rotate' | 'marquee' | 'create'>(null);

  active = computed<DocEntry | null>(() => this.docs.value.find((d) => d.key === this.activeKey.value) ?? null);
  pages = computed<PageInfo[]>(() => {
    this.version.value;
    return this.active.value?.pages ?? [];
  });
  index = computed<Map<string, RNode>>(() => {
    const m = new Map<string, RNode>();
    const t = this.tree.value;
    if (t) for (const n of t.nodes) m.set(keyOf(n), n);
    return m;
  });
  children = computed<Map<string, RNode[]>>(() => {
    const m = new Map<string, RNode[]>();
    const t = this.tree.value;
    if (!t) return m;
    for (const n of t.nodes) {
      const p = this.parentKey(n);
      if (p == null) continue;
      let arr = m.get(p);
      if (!arr) m.set(p, (arr = []));
      arr.push(n);
    }
    return m;
  });
  selectedNodes = computed<RNode[]>(() => {
    const idx = this.index.value;
    return this.selection.value.map((s) => idx.get(keyOf(s))).filter((n): n is RNode => !!n);
  });
  selectionBounds = computed<Rect | null>(() => unionRect(this.selectedNodes.value.map(nodeRect)));
  dirty = computed<boolean>(() => {
    this.version.value;
    const d = this.active.value;
    return !!d && d.doc.text() !== d.savedText;
  });

  private handlers = new Map<keyof StoreEvents, Set<Handler<any>>>();

  on<K extends keyof StoreEvents>(ev: K, fn: Handler<StoreEvents[K]>): () => void {
    let set = this.handlers.get(ev);
    if (!set) this.handlers.set(ev, (set = new Set()));
    set.add(fn);
    return () => set!.delete(fn);
  }

  emit<K extends keyof StoreEvents>(ev: K, payload: StoreEvents[K]): void {
    const set = this.handlers.get(ev);
    if (set) for (const fn of [...set]) fn(payload);
  }

  setCore(core: CoreApi): void {
    this.core.value = core;
  }

  get doc(): CoreDoc | null {
    return this.active.value?.doc ?? null;
  }

  open(text: string, opts: { name?: string; path?: string | null; key?: string; doc?: CoreDoc } = {}): DocEntry | null {
    const core = this.core.value;
    let doc: CoreDoc | undefined;
    try {
      doc = opts.doc ?? core?.open(text);
    } catch (e) {
      const errors = (e as { errors?: { msg?: string; line?: number }[] }).errors ?? [];
      this.errors.value = errors.map((x) => ({ message: x.msg ?? String(e), line: x.line }));
      this.emit('error', { message: (e as Error).message, errors });
      return null;
    }
    if (!doc) {
      this.emit('error', { message: 'core is not loaded' });
      return null;
    }
    const opened = doc.opened;
    const key = opts.key ?? opts.path ?? `doc-${Date.now().toString(36)}`;
    const entry: DocEntry = {
      key,
      name: opts.name ?? opts.path?.split('/').pop() ?? 'Untitled.up',
      path: opts.path ?? null,
      doc,
      pages: opened.pages?.length ? opened.pages : doc.pages(),
      savedText: doc.text(),
    };
    batch(() => {
      this.docs.value = [...this.docs.value.filter((d) => d.key !== key), entry];
      this.activeKey.value = key;
      this.errors.value = opened.errors ?? [];
      this.page.value = entry.pages[0]?.id ?? null;
      this.selection.value = [];
      this.hover.value = null;
      this.refresh();
    });
    this.emit('opened', { key });
    return entry;
  }

  activate(key: string): void {
    if (!this.docs.value.some((d) => d.key === key)) return;
    batch(() => {
      this.activeKey.value = key;
      this.page.value = this.active.value?.pages[0]?.id ?? null;
      this.selection.value = [];
      this.refresh();
    });
  }

  close(key: string): void {
    const d = this.docs.value.find((x) => x.key === key);
    d?.doc.close?.();
    batch(() => {
      this.docs.value = this.docs.value.filter((x) => x.key !== key);
      if (this.activeKey.value === key) {
        this.activeKey.value = this.docs.value[0]?.key ?? null;
        this.page.value = this.active.value?.pages[0]?.id ?? null;
        this.selection.value = [];
      }
      this.refresh();
    });
  }

  setPage(id: number): void {
    if (this.page.value === id) return;
    batch(() => {
      this.page.value = id;
      this.selection.value = [];
      this.hover.value = null;
      this.refresh();
    });
  }

  setMode(mode: string | null): void {
    this.mode.value = mode;
    this.refresh();
  }

  refresh(): void {
    const d = this.active.value;
    if (!d) {
      this.tree.value = null;
      this.version.value++;
      this.emit('tree', null);
      return;
    }
    d.pages = d.doc.pages();
    if (this.page.value == null || !d.pages.some((p) => p.id === this.page.value)) this.page.value = d.pages[0]?.id ?? null;
    const t = this.page.value == null ? null : normalizeTree(d.doc.renderTree(this.page.value, this.mode.value));
    batch(() => {
      this.tree.value = t;
      this.canUndo.value = d.doc.canUndo?.() ?? this.canUndo.value;
      this.canRedo.value = d.doc.canRedo?.() ?? this.canRedo.value;
      this.pruneSelection();
      this.version.value++;
    });
    this.emit('tree', t);
  }

  apply(ops: Op[], opts: { merge?: string | null; select?: Ref[] | 'inserted' } = {}): ApplyResult {
    const d = this.active.value;
    if (!d) return { ok: false, changed: [], errors: [{ message: 'no document' }] };
    const res = d.doc.apply(ops, opts.merge ?? null);
    if (!res.ok) {
      this.emit('error', { message: res.errors[0]?.message ?? 'edit failed', errors: res.errors });
      if (!res.changed?.length) return res;
    }
    batch(() => {
      this.canUndo.value = true;
      this.canRedo.value = false;
      this.refresh();
      if (opts.select === 'inserted' && res.inserted?.length) this.selection.value = res.inserted.map((id) => ({ id, sub: null }));
      else if (Array.isArray(opts.select)) this.selection.value = opts.select.map((r) => ({ id: r.id, sub: r.sub ?? null }));
    });
    this.emit('applied', { ops, changed: res.changed ?? [], merge: opts.merge ?? null });
    return res;
  }

  undo(): boolean {
    const d = this.active.value;
    if (!d) return false;
    const r = d.doc.undo();
    batch(() => {
      this.canUndo.value = r.can_undo;
      this.canRedo.value = r.can_redo;
      this.refresh();
    });
    this.emit('undo', { ok: r.ok });
    return r.ok;
  }

  redo(): boolean {
    const d = this.active.value;
    if (!d) return false;
    const r = d.doc.redo();
    batch(() => {
      this.canUndo.value = r.can_undo;
      this.canRedo.value = r.can_redo;
      this.refresh();
    });
    this.emit('redo', { ok: r.ok });
    return r.ok;
  }

  replace(text: string, by: 'agent' | 'editor' | 'file' = 'agent'): { added: number[]; removed: number[] } {
    const d = this.active.value;
    if (!d) return { added: [], removed: [] };
    if (text === d.doc.text()) return { added: [], removed: [] };
    const r = d.doc.replace(text);
    if (!r.ok) {
      this.errors.value = r.errors ?? [];
      this.emit('error', { message: r.errors?.[0]?.message ?? 'reload failed', errors: r.errors });
    } else this.errors.value = r.errors ?? [];
    batch(() => {
      this.canUndo.value = true;
      this.refresh();
    });
    if (by !== 'editor') d.savedText = d.doc.text();
    this.emit('replaced', { added: r.new ?? [], removed: r.removed ?? [], by });
    return { added: r.new ?? [], removed: r.removed ?? [] };
  }

  text(): string {
    return this.active.value?.doc.text() ?? '';
  }

  markSaved(text?: string): void {
    const d = this.active.value;
    if (!d) return;
    d.savedText = text ?? d.doc.text();
    this.version.value++;
    this.emit('saved', { key: d.key, text: d.savedText });
  }

  node(id: number, sub: string | null = null): NodeInfo | null {
    this.version.value;
    return this.active.value?.doc.node(id, sub) ?? null;
  }

  rnode(r: Ref): RNode | undefined {
    return this.index.value.get(keyOf(r));
  }

  parentKey(n: RNode): string | null {
    return parentKeyOf(n);
  }

  parentOf(r: Ref): RNode | undefined {
    const n = this.rnode(r);
    if (!n) return undefined;
    const k = this.parentKey(n);
    return k == null ? undefined : this.index.value.get(k);
  }

  private flowCache = new Map<string, Flow>();
  private flowVersion = -1;

  flow(r: Ref | null): Flow {
    if (!r) return 'free';
    const n = this.rnode(r);
    if (!n || !n.layout || n.kind === 'text' || n.instance) return null;
    const v = this.version.value;
    if (v !== this.flowVersion) {
      this.flowCache.clear();
      this.flowVersion = v;
    }
    const k = keyOf(n);
    const hit = this.flowCache.get(k);
    if (hit !== undefined) return hit;
    let f: Flow = n.layout.dir === 'row' ? 'row' : n.layout.dir === 'col' ? 'col' : 'free';
    const info = this.node(n.id, n.sub ?? null);
    if (info) {
      const kind = String(info.kind ?? '');
      const props = (info.props ?? []) as [string, string][];
      const get = (key: string) => props.find(([a]) => a === key)?.[1]?.toLowerCase();
      if (FREE_KINDS.has(kind)) f = 'free';
      const lay = get('layout') ?? get('dir') ?? get('direction');
      if (lay && FREE_DIRS.has(lay)) f = 'free';
    }
    this.flowCache.set(k, f);
    return f;
  }

  placedFree(r: Ref): boolean {
    const n = this.rnode(r);
    if (!n) return false;
    const p = this.parentOf(n);
    if (!p || this.flow(p) === 'free') return true;
    const info = this.node(n.id, n.sub ?? null);
    const props = (info?.props ?? []) as [string, string][];
    return props.some(([k, v]) => ABS_KEYS.has(k) || ((k === 'pos' || k === 'position') && ABS_POS.has(v.toLowerCase())));
  }

  childrenOf(r: Ref | null): RNode[] {
    if (!r) {
      const t = this.tree.value;
      if (!t) return [];
      return t.frames.map((id) => this.index.value.get(`${id}`)).filter((n): n is RNode => !!n);
    }
    return this.children.value.get(keyOf(r)) ?? [];
  }

  ancestors(r: Ref): RNode[] {
    const out: RNode[] = [];
    let p = this.parentOf(r);
    while (p) {
      out.push(p);
      p = this.parentOf(p);
    }
    return out;
  }

  topFrameOf(r: Ref): RNode | undefined {
    const chain = [this.rnode(r), ...this.ancestors(r)].filter(Boolean) as RNode[];
    return chain[chain.length - 1];
  }

  select(refs: Ref[], how: 'replace' | 'add' | 'toggle' = 'replace'): void {
    const norm = refs.map((r) => ({ id: r.id, sub: r.sub ?? null }));
    if (how === 'replace') {
      this.selection.value = dedupe(norm);
      return;
    }
    const cur = [...this.selection.value];
    for (const r of norm) {
      const i = cur.findIndex((c) => sameRef(c, r));
      if (i >= 0) {
        if (how === 'toggle') cur.splice(i, 1);
      } else cur.push(r);
    }
    this.selection.value = cur;
  }

  clearSelection(): void {
    if (this.selection.value.length) this.selection.value = [];
  }

  isSelected(r: Ref): boolean {
    return this.selection.value.some((s) => sameRef(s, r));
  }

  setHover(r: Ref | null): void {
    const cur = this.hover.value;
    if (!r && !cur) return;
    if (r && cur && sameRef(r, cur)) return;
    this.hover.value = r ? { id: r.id, sub: r.sub ?? null } : null;
  }

  setTool(t: Tool): void {
    this.tool.value = t;
  }

  setViewport(v: Partial<Viewport>): void {
    const cur = this.viewport.value;
    const z = clampZoom(v.zoom ?? cur.zoom);
    this.viewport.value = { x: v.x ?? cur.x, y: v.y ?? cur.y, zoom: z };
  }

  toScreen(p: Point): Point {
    const v = this.viewport.value;
    return { x: (p.x - v.x) * v.zoom, y: (p.y - v.y) * v.zoom };
  }

  toPage(p: Point): Point {
    const v = this.viewport.value;
    return { x: p.x / v.zoom + v.x, y: p.y / v.zoom + v.y };
  }

  zoomAt(screen: Point, zoom: number): void {
    const v = this.viewport.value;
    const z = clampZoom(zoom);
    const px = screen.x / v.zoom + v.x;
    const py = screen.y / v.zoom + v.y;
    this.viewport.value = { x: px - screen.x / z, y: py - screen.y / z, zoom: z };
  }

  zoomBy(factor: number, screen?: Point): void {
    const c = screen ?? { x: this.canvasSize.value.w / 2, y: this.canvasSize.value.h / 2 };
    this.zoomAt(c, this.viewport.value.zoom * factor);
  }

  panBy(dxScreen: number, dyScreen: number): void {
    const v = this.viewport.value;
    this.viewport.value = { x: v.x - dxScreen / v.zoom, y: v.y - dyScreen / v.zoom, zoom: v.zoom };
  }

  zoomTo(rect: Rect, opts: { padding?: number; animate?: boolean; maxZoom?: number } = {}): void {
    this.emit('zoom-to', { rect, padding: opts.padding ?? 64, animate: opts.animate ?? true, maxZoom: opts.maxZoom ?? 8 });
  }

  viewportFor(rect: Rect, padding = 64, maxZoom = 8): Viewport {
    const { w, h } = this.canvasSize.value;
    const aw = Math.max(1, w - padding * 2);
    const ah = Math.max(1, h - padding * 2);
    const z = clampZoom(Math.min(maxZoom, aw / Math.max(rect.w, 1e-3), ah / Math.max(rect.h, 1e-3)));
    return { x: rect.x + rect.w / 2 - w / 2 / z, y: rect.y + rect.h / 2 - h / 2 / z, zoom: z };
  }

  pageBounds(): Rect | null {
    return unionRect(this.childrenOf(null).map(nodeRect));
  }

  fitAll(animate = true): void {
    const r = this.pageBounds();
    if (r) this.zoomTo(r, { animate, maxZoom: 1 });
  }

  fitSelection(animate = true): void {
    const r = this.selectionBounds.value;
    if (r) this.zoomTo(r, { animate, maxZoom: 8 });
    else this.fitAll(animate);
  }

  zoomToDefect(d: Defect): void {
    this.activeDefect.value = d.id;
    const [x, y, w, h] = d.rect;
    this.zoomTo({ x, y, w, h }, { padding: 120, maxZoom: 4 });
  }

  editText(r: Ref): void {
    this.emit('edit-text', r);
  }

  runChecks(node?: number | null): Defect[] {
    const d = this.active.value;
    const rep = d?.doc.check?.(node ?? null);
    this.defects.value = rep?.defects ?? [];
    return this.defects.value;
  }

  exportCode(node: number, target: string): ExportResult | null {
    return this.active.value?.doc.exportCode?.(node, target) ?? null;
  }

  png(node: number, scale = 2): Uint8Array | null {
    return this.active.value?.doc.png?.(node, scale) ?? null;
  }

  registerAction(a: Action): () => void {
    this.actions.value = [...this.actions.value.filter((x) => x.id !== a.id), a];
    return () => {
      this.actions.value = this.actions.value.filter((x) => x.id !== a.id);
    };
  }

  runAction(id: string): boolean {
    const a = this.actions.value.find((x) => x.id === id);
    if (!a || (a.enabled && !a.enabled())) return false;
    a.run();
    return true;
  }

  private pruneSelection(): void {
    const idx = this.index.value;
    const sel = this.selection.value.filter((s) => idx.has(keyOf(s)));
    if (sel.length !== this.selection.value.length) this.selection.value = sel;
    const h = this.hover.value;
    if (h && !idx.has(keyOf(h))) this.hover.value = null;
    const e = this.editingText.value;
    if (e && !idx.has(keyOf(e))) this.editingText.value = null;
  }
}

function dedupe(refs: Selection[]): Selection[] {
  const seen = new Set<string>();
  return refs.filter((r) => {
    const k = keyOf(r);
    if (seen.has(k)) return false;
    seen.add(k);
    return true;
  });
}

export const store = new Store();
export type { Store };
