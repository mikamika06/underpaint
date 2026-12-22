import { signal, computed } from '@preact/signals';
import { useEffect, useMemo, useRef, useState } from 'preact/hooks';
import { store, keyOf } from '../state/store';
import type { RNode, Op } from '../state/types';
import { Tabs, Tree, Button, Icon, openContextMenu, toast, type TreeRow, type DropPos, type MenuItem } from '../ui';
import { kindIcon, displayName, leftTab } from './model';
import { AssetsPanel } from './AssetsPanel';
import { PagesSection } from './PagesSection';
import './left.css';

export const expanded = signal<Set<string>>(new Set());
export const renameRequest = signal<string | null>(null);
const query = signal('');
const searching = signal(false);
const contentCache = new Map<number, string | null>();
let cacheVersion = -1;

const CONTAINERS = new Set(['screen', 'frame', 'row', 'col', 'stack', 'grid', 'free']);

function content(n: RNode): string | null {
  if (cacheVersion !== store.version.value) {
    contentCache.clear();
    cacheVersion = store.version.value;
  }
  if (n.sub) return null;
  if (!contentCache.has(n.id)) contentCache.set(n.id, store.node(n.id)?.content ?? null);
  return contentCache.get(n.id) ?? null;
}

function isLocked(n: RNode): boolean {
  if (n.locked) return true;
  if (n.sub) return false;
  return store.node(n.id)?.props.some(([k, v]) => k === 'locked' && v === 'true') ?? false;
}

export function labelOf(n: RNode): string {
  if (n.sub) return n.name ?? n.sub.split('/').pop() ?? n.kind;
  return displayName(n, n.kind === 'text' && !n.name ? content(n) : null);
}

export const layerRows = computed<TreeRow[]>(() => {
  const t = store.tree.value;
  store.version.value;
  if (!t) return [];
  const open = expanded.value;
  const sel = new Set(store.selection.value.map((s) => keyOf(s)));
  const hov = store.hover.value ? keyOf(store.hover.value) : null;
  const q = query.value.trim().toLowerCase();
  const rows: TreeRow[] = [];
  const kidsOf = (n: RNode | null) => store.childrenOf(n ? { id: n.id, sub: n.sub } : null);
  const matches = new Set<string>();
  if (q) {
    const visit = (n: RNode): boolean => {
      let hit = labelOf(n).toLowerCase().includes(q);
      for (const c of kidsOf(n)) if (visit(c)) hit = true;
      if (hit) matches.add(keyOf(n));
      return hit;
    };
    for (const f of kidsOf(null)) visit(f);
  }
  const walk = (n: RNode, depth: number, inSel: boolean) => {
    const k = keyOf(n);
    if (q && !matches.has(k)) return;
    const kids = kidsOf(n);
    const isOpen = q ? kids.length > 0 : open.has(k);
    const selected = sel.has(k);
    const comp = !!n.component || !!n.instance || /^[A-Z]/.test(n.kind);
    rows.push({
      key: k,
      depth,
      label: labelOf(n),
      icon: kindIcon(n),
      tone: comp ? 'component' : n.kind === 'screen' || (depth === 0 && n.parent == null) ? 'screen' : undefined,
      expandable: kids.length > 0,
      expanded: isOpen,
      selected,
      inSelected: inSel && !selected,
      hovered: hov === k,
      hidden: !n.visible,
      locked: isLocked(n),
      droppable: !n.sub && !n.instance && CONTAINERS.has(n.kind),
      draggable: !n.sub,
    });
    if (isOpen) for (const c of kids) walk(c, depth + 1, inSel || selected);
  };
  for (const f of kidsOf(null)) walk(f, 0, false);
  return rows;
});

export function revealSelection(): void {
  const open = new Set(expanded.value);
  let changed = false;
  for (const s of store.selection.value) {
    for (const a of store.ancestors(s)) {
      const k = keyOf(a);
      if (!open.has(k)) {
        open.add(k);
        changed = true;
      }
    }
  }
  if (changed) expanded.value = open;
}

function refOf(key: string): { id: number; sub: string | null } {
  const i = key.indexOf(':');
  return i < 0 ? { id: Number(key), sub: null } : { id: Number(key.slice(0, i)), sub: key.slice(i + 1) };
}

function parentId(n: RNode): number | null {
  const p = store.parentOf({ id: n.id, sub: n.sub });
  if (p) return p.sub ? null : p.id;
  return store.page.value;
}

function siblingsOf(parent: number | null): RNode[] {
  if (parent == null || parent === store.page.value) return store.childrenOf(null);
  return store.childrenOf({ id: parent, sub: null }).filter((c) => !c.sub);
}

export function moveOps(keys: string[], target: string, pos: DropPos): Op[] {
  const tn = store.rnode(refOf(target));
  if (!tn) return [];
  const moving = keys.map((k) => store.rnode(refOf(k))).filter((n): n is RNode => !!n && !n.sub);
  if (!moving.length) return [];
  const destParent = pos === 'inside' ? tn.id : parentId(tn);
  if (destParent == null) return [];
  const sibs = siblingsOf(destParent).filter((s) => !moving.some((m) => m.id === s.id));
  let index = pos === 'inside' ? sibs.length : sibs.findIndex((s) => s.id === tn.id) + (pos === 'after' ? 1 : 0);
  if (index < 0) index = sibs.length;
  return moving.map((m, i) => ({ op: 'move', id: m.id, parent: destParent, index: index + i }) as Op);
}

function canDrop(keys: string[], target: string, pos: DropPos): boolean {
  const tn = store.rnode(refOf(target));
  if (!tn || tn.sub) return false;
  if (pos === 'inside' && (tn.instance || !CONTAINERS.has(tn.kind))) return false;
  for (const k of keys) {
    const r = refOf(k);
    if (r.sub) return false;
    if (r.id === tn.id) return false;
    if (store.ancestors(tn).some((a) => a.id === r.id && !a.sub)) return false;
  }
  return true;
}

export function toggleHidden(refs: { id: number; sub: string | null }[]): void {
  const ops: Op[] = [];
  for (const r of refs) {
    const n = store.rnode(r);
    if (!n) continue;
    ops.push((r.sub ? { op: 'set', id: r.id, sub: r.sub, props: { visible: n.visible ? 'false' : null } } : { op: 'set', id: r.id, props: { visible: n.visible ? 'false' : null } }) as Op);
  }
  if (ops.length) store.apply(ops);
}

export function toggleLocked(refs: { id: number; sub: string | null }[]): void {
  const ops: Op[] = [];
  for (const r of refs) {
    const n = store.rnode(r);
    if (!n || r.sub) continue;
    ops.push({ op: 'set', id: r.id, props: { locked: isLocked(n) ? null : 'true' } });
  }
  if (ops.length) store.apply(ops);
}

export function deleteRefs(refs: { id: number; sub: string | null }[]): void {
  const ops = refs.filter((r) => !r.sub).map((r) => ({ op: 'delete', id: r.id }) as Op);
  if (ops.length) store.apply(ops, { select: [] });
}

function layerMenu(key: string, renameStart: (k: string) => void): MenuItem[] {
  const ref = refOf(key);
  if (!store.isSelected(ref)) store.select([ref]);
  const sel = store.selection.value;
  const n = store.rnode(ref);
  const act = (id: string, label: string, shortcut?: string, extra: Partial<MenuItem & { icon: string }> = {}): MenuItem | null => {
    const a = store.actions.value.find((x) => x.id === id);
    if (!a) return null;
    return { label, shortcut: shortcut ?? a.shortcut, disabled: a.enabled ? !a.enabled() : false, run: () => store.runAction(id), ...extra } as MenuItem;
  };
  const items: (MenuItem | null)[] = [
    act('copy', 'Copy'),
    act('paste', 'Paste here'),
    act('duplicate', 'Duplicate'),
    { separator: true },
    act('frame-selection', 'Frame selection'),
    act('auto-layout', 'Add auto layout'),
    act('create-component', 'Create component', undefined, { icon: 'component', tone: 'component' }),
    { separator: true },
    { label: 'Zoom to selection', shortcut: 'shift+2', run: () => store.fitSelection() },
    { label: n?.visible === false ? 'Show' : 'Hide', shortcut: 'shift+mod+h', run: () => toggleHidden(sel) },
    { label: n && isLocked(n) ? 'Unlock' : 'Lock', shortcut: 'shift+mod+l', disabled: !!ref.sub, run: () => toggleLocked(sel) },
    { label: 'Rename', shortcut: 'mod+r', disabled: !!ref.sub, run: () => renameStart(key) },
    { separator: true },
    { label: 'Delete', shortcut: 'delete', danger: true, disabled: sel.every((s) => !!s.sub), run: () => deleteRefs(sel) },
  ];
  const out = items.filter((x): x is MenuItem => !!x);
  return out.filter((x, i) => !('separator' in x) || (i > 0 && !('separator' in out[i - 1]) && i < out.length - 1));
}

function LayersTree() {
  const rows = layerRows.value;
  const [renaming, setRenaming] = useState<string | null>(null);
  const lastSel = useRef<string | null>(null);
  const req = renameRequest.value;
  useEffect(() => {
    if (!req) return;
    revealSelection();
    setRenaming(req);
    renameRequest.value = null;
  }, [req]);
  const sel = store.selection.value;
  const focusKey = sel.length ? keyOf(sel[sel.length - 1]) : null;
  useEffect(() => {
    revealSelection();
  }, [focusKey]);
  return (
    <Tree
      rows={rows}
      label="Layers"
      scrollTo={focusKey}
      renaming={renaming}
      onRenameDone={() => setRenaming(null)}
      onHover={(k) => store.setHover(k ? refOf(k) : null)}
      onSelect={(k, m) => {
        const ref = refOf(k);
        if (m.shift && lastSel.current) {
          const a = rows.findIndex((r) => r.key === lastSel.current);
          const b = rows.findIndex((r) => r.key === k);
          if (a >= 0 && b >= 0) {
            const [lo, hi] = a < b ? [a, b] : [b, a];
            const depth = rows[b].depth;
            store.select(rows.slice(lo, hi + 1).filter((r) => r.depth === depth).map((r) => refOf(r.key)), 'add');
            return;
          }
        }
        lastSel.current = k;
        store.select([ref], m.meta ? 'toggle' : 'replace');
      }}
      onActivate={(k) => {
        store.select([refOf(k)]);
        store.fitSelection();
      }}
      onToggle={(k, deep) => {
        const open = new Set(expanded.value);
        const closing = open.has(k);
        const apply = (key: string) => (closing ? open.delete(key) : open.add(key));
        apply(k);
        if (deep) {
          const walk = (r: { id: number; sub: string | null }) => {
            for (const c of store.childrenOf(r)) {
              apply(keyOf(c));
              walk(c);
            }
          };
          walk(refOf(k));
        }
        expanded.value = open;
      }}
      onRename={(k, name) => {
        const r = refOf(k);
        if (r.sub) return;
        const res = store.apply([{ op: 'rename', id: r.id, name }]);
        if (!res.ok) toast(res.errors[0]?.message ?? 'Could not rename', { kind: 'error' });
      }}
      onToggleHidden={(k) => toggleHidden([refOf(k)])}
      onToggleLocked={(k) => toggleLocked([refOf(k)])}
      onMove={(keys, target, pos) => {
        const ops = moveOps(keys, target, pos);
        if (!ops.length) return;
        const res = store.apply(ops, { select: keys.map(refOf) });
        if (!res.ok) toast(res.errors[0]?.message ?? 'Could not move', { kind: 'error' });
      }}
      canDrop={canDrop}
      onContextMenu={(k, e) => openContextMenu(e, layerMenu(k, setRenaming))}
      empty={
        <div class="up-left-empty">
          <Icon name="layers" size={20} />
          <span>{query.value ? `No layers match “${query.value}”` : 'This page is empty'}</span>
          {!query.value && <span class="up-faint">Draw a frame with F, or let your agent write one</span>}
        </div>
      }
    />
  );
}

function LayersSearch() {
  const ref = useRef<HTMLInputElement>(null);
  useEffect(() => ref.current?.focus(), []);
  return (
    <div class="up-left-search">
      <Icon name="search" size={14} />
      <input
        ref={ref}
        value={query.value}
        placeholder="Find layers"
        spellcheck={false}
        onInput={(e) => (query.value = (e.target as HTMLInputElement).value)}
        onKeyDown={(e) => {
          if (e.key === 'Escape') {
            e.stopPropagation();
            query.value = '';
            searching.value = false;
          }
        }}
      />
      <Button
        icon="x"
        size="sm"
        tip="Close search"
        onClick={() => {
          query.value = '';
          searching.value = false;
        }}
      />
    </div>
  );
}

export function LeftPanel() {
  const tab = leftTab.value;
  const count = useMemo(() => layerRows.value.length, [layerRows.value]);
  return (
    <div class="up-left" data-panel="left">
      <Tabs
        value={tab}
        tabs={[
          { value: 'layers', label: 'Layers' },
          { value: 'assets', label: 'Assets' },
        ]}
        onChange={(v) => (leftTab.value = v)}
        trailing={tab === 'layers' && <Button icon="search" tip="Find layers" kbd="mod+f" active={searching.value} onClick={() => (searching.value = !searching.value)} />}
      />
      {tab === 'layers' ? (
        <>
          <PagesSection />
          <div class="up-layers" data-count={count}>
            <div class="up-layers-head">
              <span>Layers</span>
            </div>
            {searching.value && <LayersSearch />}
            <div class="up-layers-body">
              <LayersTree />
            </div>
          </div>
        </>
      ) : (
        <AssetsPanel />
      )}
    </div>
  );
}
