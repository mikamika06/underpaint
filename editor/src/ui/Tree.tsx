import type { ComponentChildren } from 'preact';
import { useEffect, useLayoutEffect, useRef, useState } from 'preact/hooks';
import { Icon, type IconName } from './Icon';
import { tipProps } from './Tooltip';
import './tree.css';

export interface TreeRow {
  key: string;
  depth: number;
  label: string;
  icon: IconName;
  tone?: 'component' | 'muted' | 'screen';
  expandable: boolean;
  expanded: boolean;
  selected: boolean;
  inSelected?: boolean;
  hovered?: boolean;
  hidden?: boolean;
  locked?: boolean;
  droppable?: boolean;
  draggable?: boolean;
  hint?: string;
  badge?: ComponentChildren;
}

export type DropPos = 'before' | 'after' | 'inside';

export interface TreeProps {
  rows: TreeRow[];
  rowHeight?: number;
  indent?: number;
  onToggle?: (key: string, deep: boolean) => void;
  onSelect?: (key: string, mods: { shift: boolean; meta: boolean }) => void;
  onRename?: (key: string, name: string) => void;
  onHover?: (key: string | null) => void;
  onMove?: (keys: string[], target: string, pos: DropPos) => void;
  canDrop?: (keys: string[], target: string, pos: DropPos) => boolean;
  onToggleHidden?: (key: string) => void;
  onToggleLocked?: (key: string) => void;
  onContextMenu?: (key: string, e: MouseEvent) => void;
  onActivate?: (key: string) => void;
  scrollTo?: string | null;
  renaming?: string | null;
  onRenameDone?: () => void;
  empty?: ComponentChildren;
  label?: string;
}

interface DragState {
  keys: string[];
  startY: number;
  startX: number;
  active: boolean;
  target: { key: string; pos: DropPos; depth: number; index: number } | null;
  pointerId: number;
}

export function Tree(p: TreeProps) {
  const rh = p.rowHeight ?? 28;
  const indent = p.indent ?? 12;
  const scroller = useRef<HTMLDivElement>(null);
  const [scrollTop, setScrollTop] = useState(0);
  const [height, setHeight] = useState(400);
  const [renaming, setRenaming] = useState<string | null>(null);
  const [drop, setDrop] = useState<DragState['target']>(null);
  const [dragging, setDragging] = useState<string[] | null>(null);
  const drag = useRef<DragState | null>(null);
  const autoScroll = useRef(0);

  useEffect(() => {
    if (p.renaming !== undefined) setRenaming(p.renaming);
  }, [p.renaming]);

  useLayoutEffect(() => {
    const el = scroller.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setHeight(el.clientHeight));
    ro.observe(el);
    setHeight(el.clientHeight);
    return () => ro.disconnect();
  }, []);

  useEffect(() => {
    if (!p.scrollTo) return;
    const i = p.rows.findIndex((r) => r.key === p.scrollTo);
    const el = scroller.current;
    if (i < 0 || !el) return;
    const top = i * rh;
    if (top < el.scrollTop) el.scrollTop = top - rh;
    else if (top + rh > el.scrollTop + el.clientHeight) el.scrollTop = top + rh * 2 - el.clientHeight;
  }, [p.scrollTo]);

  const first = Math.max(0, Math.floor(scrollTop / rh) - 6);
  const last = Math.min(p.rows.length, Math.ceil((scrollTop + height) / rh) + 6);
  const visible = p.rows.slice(first, last);

  const targetAt = (clientY: number, keys: string[]): DragState['target'] => {
    const el = scroller.current!;
    const r = el.getBoundingClientRect();
    const y = clientY - r.top + el.scrollTop;
    let i = Math.floor(y / rh);
    if (i < 0) i = 0;
    if (i >= p.rows.length) {
      const lastRow = p.rows[p.rows.length - 1];
      if (!lastRow) return null;
      let k = p.rows.length - 1;
      while (k > 0 && p.rows[k].depth > 0) k--;
      return { key: p.rows[k].key, pos: 'after', depth: p.rows[k].depth, index: p.rows.length };
    }
    const row = p.rows[i];
    const rel = (y - i * rh) / rh;
    let pos: DropPos;
    if (row.droppable) pos = rel < 0.25 ? 'before' : rel > 0.75 ? 'after' : 'inside';
    else pos = rel < 0.5 ? 'before' : 'after';
    let key = row.key;
    let depth = row.depth;
    let index = i;
    if (pos === 'after' && row.expanded && p.rows[i + 1] && p.rows[i + 1].depth > row.depth) {
      key = p.rows[i + 1].key;
      depth = p.rows[i + 1].depth;
      pos = 'before';
      index = i + 1;
    } else if (pos === 'after') index = i + 1;
    if (keys.includes(key)) return null;
    if (p.canDrop && !p.canDrop(keys, key, pos)) return null;
    return { key, pos, depth, index };
  };

  const onRowDown = (row: TreeRow) => (e: PointerEvent) => {
    if (e.button !== 0 || renaming) return;
    if ((e.target as HTMLElement).closest('.up-tree-act, .up-tree-chev')) return;
    const keys = row.selected ? p.rows.filter((r) => r.selected).map((r) => r.key) : [row.key];
    drag.current = { keys, startY: e.clientY, startX: e.clientX, active: false, target: null, pointerId: e.pointerId };
  };

  useEffect(() => {
    const move = (e: PointerEvent) => {
      const d = drag.current;
      if (!d || !p.onMove) return;
      if (!d.active) {
        if (Math.abs(e.clientY - d.startY) + Math.abs(e.clientX - d.startX) < 5) return;
        d.active = true;
        setDragging(d.keys);
        document.body.classList.add('up-dragging');
      }
      d.target = targetAt(e.clientY, d.keys);
      setDrop(d.target);
      const el = scroller.current!;
      const r = el.getBoundingClientRect();
      const edge = 28;
      cancelAnimationFrame(autoScroll.current);
      const speed = e.clientY < r.top + edge ? -(r.top + edge - e.clientY) / 2 : e.clientY > r.bottom - edge ? (e.clientY - (r.bottom - edge)) / 2 : 0;
      if (speed) {
        const tick = () => {
          el.scrollTop += speed;
          autoScroll.current = requestAnimationFrame(tick);
        };
        autoScroll.current = requestAnimationFrame(tick);
      }
    };
    const up = () => {
      const d = drag.current;
      drag.current = null;
      cancelAnimationFrame(autoScroll.current);
      document.body.classList.remove('up-dragging');
      if (d?.active) {
        setDragging(null);
        setDrop(null);
        if (d.target) p.onMove?.(d.keys, d.target.key, d.target.pos);
      }
    };
    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', up);
    window.addEventListener('pointercancel', up);
    return () => {
      window.removeEventListener('pointermove', move);
      window.removeEventListener('pointerup', up);
      window.removeEventListener('pointercancel', up);
    };
  });

  const onKey = (e: KeyboardEvent) => {
    if (renaming) return;
    const sel = p.rows.findIndex((r) => r.selected);
    const row = p.rows[sel];
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      const n = Math.max(0, Math.min(p.rows.length - 1, sel + (e.key === 'ArrowDown' ? 1 : -1)));
      if (p.rows[n]) p.onSelect?.(p.rows[n].key, { shift: e.shiftKey, meta: false });
    } else if (e.key === 'ArrowRight' && row?.expandable && !row.expanded) {
      e.preventDefault();
      p.onToggle?.(row.key, e.altKey);
    } else if (e.key === 'ArrowLeft' && row) {
      e.preventDefault();
      if (row.expandable && row.expanded) p.onToggle?.(row.key, e.altKey);
      else {
        for (let i = sel - 1; i >= 0; i--) if (p.rows[i].depth < row.depth) return p.onSelect?.(p.rows[i].key, { shift: false, meta: false });
      }
    } else if (e.key === 'Enter' && row && p.onRename) {
      e.preventDefault();
      setRenaming(row.key);
    }
  };

  const dropLine = drop && drop.pos !== 'inside' ? (drop.pos === 'before' ? drop.index : drop.index) * rh : null;
  const dropInside = drop && drop.pos === 'inside' ? p.rows.findIndex((r) => r.key === drop.key) : -1;

  return (
    <div
      ref={scroller}
      class={`up-tree ${dragging ? 'is-dragging' : ''}`}
      role="tree"
      aria-label={p.label}
      tabIndex={0}
      onScroll={(e) => setScrollTop((e.currentTarget as HTMLElement).scrollTop)}
      onKeyDown={onKey}
      onPointerLeave={() => p.onHover?.(null)}
    >
      {p.rows.length === 0 && p.empty}
      <div class="up-tree-inner" style={{ height: `${p.rows.length * rh}px` }}>
        {visible.map((row, k) => {
          const i = first + k;
          const isRenaming = renaming === row.key;
          return (
            <div
              key={row.key}
              role="treeitem"
              aria-selected={row.selected}
              aria-expanded={row.expandable ? row.expanded : undefined}
              aria-level={row.depth + 1}
              data-key={row.key}
              class={`up-tree-row ${row.selected ? 'is-selected' : ''} ${row.inSelected ? 'is-in-selected' : ''} ${row.hovered ? 'is-hovered' : ''} ${row.hidden ? 'is-hidden' : ''} ${row.locked ? 'is-locked' : ''} ${row.tone ? `tone-${row.tone}` : ''} ${dragging?.includes(row.key) ? 'is-ghost' : ''} ${dropInside === i ? 'is-drop-inside' : ''} ${row.selected && p.rows[i - 1]?.selected ? 'join-top' : ''} ${row.selected && p.rows[i + 1]?.selected ? 'join-bottom' : ''}`}
              style={{ top: `${i * rh}px`, height: `${rh}px`, paddingLeft: `${4 + row.depth * indent}px` }}
              onPointerDown={onRowDown(row)}
              onPointerEnter={() => p.onHover?.(row.key)}
              onClick={(e) => {
                if (drag.current?.active) return;
                p.onSelect?.(row.key, { shift: e.shiftKey, meta: e.metaKey || e.ctrlKey });
              }}
              onDblClick={(e) => {
                if ((e.target as HTMLElement).closest('.up-tree-label') && p.onRename) setRenaming(row.key);
                else p.onActivate?.(row.key);
              }}
              onContextMenu={(e) => {
                if (p.onContextMenu) {
                  e.preventDefault();
                  p.onContextMenu(row.key, e);
                }
              }}
            >
              <span
                class={`up-tree-chev ${row.expandable ? '' : 'is-leaf'} ${row.expanded ? 'is-open' : ''}`}
                onClick={(e) => {
                  e.stopPropagation();
                  if (row.expandable) p.onToggle?.(row.key, e.altKey);
                }}
              >
                {row.expandable && <Icon name="chevron-right" size={12} />}
              </span>
              <Icon name={row.icon} size={14} class="up-tree-icon" />
              {isRenaming ? (
                <RenameInput
                  value={row.label}
                  onDone={(v) => {
                    setRenaming(null);
                    p.onRenameDone?.();
                    if (v != null && v.trim() && v !== row.label) p.onRename?.(row.key, v.trim());
                  }}
                />
              ) : (
                <span class="up-tree-label">{row.label}</span>
              )}
              {row.hint && !isRenaming && <span class="up-tree-hint">{row.hint}</span>}
              {row.badge}
              {!isRenaming && (p.onToggleHidden || p.onToggleLocked) && (
                <span class="up-tree-acts">
                  {p.onToggleLocked && (
                    <button
                      type="button"
                      class={`up-tree-act ${row.locked ? 'is-set' : ''}`}
                      {...tipProps(row.locked ? 'Unlock' : 'Lock', 'shift+mod+l')}
                      onClick={(e) => {
                        e.stopPropagation();
                        p.onToggleLocked!(row.key);
                      }}
                    >
                      <Icon name={row.locked ? 'lock' : 'lock-open'} size={14} />
                    </button>
                  )}
                  {p.onToggleHidden && (
                    <button
                      type="button"
                      class={`up-tree-act ${row.hidden ? 'is-set' : ''}`}
                      {...tipProps(row.hidden ? 'Show' : 'Hide', 'shift+mod+h')}
                      onClick={(e) => {
                        e.stopPropagation();
                        p.onToggleHidden!(row.key);
                      }}
                    >
                      <Icon name={row.hidden ? 'eye-off' : 'eye'} size={14} />
                    </button>
                  )}
                </span>
              )}
            </div>
          );
        })}
        {dropLine != null && drop && (
          <div class="up-tree-drop" style={{ top: `${dropLine - 1}px`, left: `${4 + drop.depth * indent + 14}px` }} />
        )}
      </div>
    </div>
  );
}

function RenameInput({ value, onDone }: { value: string; onDone: (v: string | null) => void }) {
  const ref = useRef<HTMLInputElement>(null);
  const done = useRef(false);
  useEffect(() => {
    ref.current?.focus();
    ref.current?.select();
  }, []);
  const finish = (v: string | null) => {
    if (done.current) return;
    done.current = true;
    onDone(v);
  };
  return (
    <input
      ref={ref}
      class="up-tree-rename"
      defaultValue={value}
      spellcheck={false}
      onPointerDown={(e) => e.stopPropagation()}
      onClick={(e) => e.stopPropagation()}
      onKeyDown={(e) => {
        e.stopPropagation();
        if (e.key === 'Enter') finish((e.target as HTMLInputElement).value);
        else if (e.key === 'Escape') finish(null);
      }}
      onBlur={(e) => finish((e.target as HTMLInputElement).value)}
    />
  );
}
