import { signal } from '@preact/signals';
import { useEffect, useMemo, useRef, useState } from 'preact/hooks';
import { Icon, type IconName } from './Icon';
import { Kbd } from './Kbd';
import { fuzzy, Highlight } from './fuzzy';
import { pushLayer } from './layer';
import { isMac } from './keys';
import './palette.css';

export interface PaletteItem {
  id: string;
  label: string;
  group: string;
  icon?: IconName;
  tone?: 'component';
  hint?: string;
  shortcut?: string;
  keywords?: string;
  run: () => void;
  disabled?: boolean;
}

type Source = (query: string) => PaletteItem[];

const sources = new Map<string, Source>();
export const paletteOpen = signal(false);
const GROUP_ORDER = ['Actions', 'Pages', 'Layers', 'Components', 'Tokens'];

export function registerPaletteSource(id: string, fn: Source): () => void {
  sources.set(id, fn);
  return () => {
    if (sources.get(id) === fn) sources.delete(id);
  };
}

export function openPalette(): void {
  paletteOpen.value = true;
}

export function closePalette(): void {
  paletteOpen.value = false;
}

if (typeof window !== 'undefined') {
  window.addEventListener(
    'keydown',
    (e) => {
      if ((isMac ? e.metaKey : e.ctrlKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        e.stopPropagation();
        paletteOpen.value = !paletteOpen.value;
      }
    },
    true,
  );
}

export function CommandPaletteHost() {
  if (!paletteOpen.value) return null;
  return <Palette />;
}

function Palette() {
  const [q, setQ] = useState('');
  const [hi, setHi] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const box = useRef<HTMLDivElement>(null);

  useEffect(() => {
    input.current?.focus();
    const prev = document.activeElement as HTMLElement | null;
    const pop = pushLayer({ el: () => box.current, anchor: () => null, close: closePalette });
    return () => {
      pop();
      prev?.focus?.({ preventScroll: true });
    };
  }, []);

  const results = useMemo(() => {
    const all: PaletteItem[] = [];
    for (const fn of sources.values()) {
      try {
        all.push(...fn(q));
      } catch {}
    }
    const scored = all
      .map((it) => {
        const h = fuzzy(q, it.label);
        const k = !h && it.keywords ? fuzzy(q, it.keywords) : null;
        if (!h && !k) return null;
        return { it, marks: h?.marks ?? [], score: (h?.score ?? (k!.score - 50)) - (it.disabled ? 500 : 0) };
      })
      .filter((x): x is { it: PaletteItem; marks: number[]; score: number } => !!x);
    const byGroup = new Map<string, typeof scored>();
    for (const s of scored) {
      let g = byGroup.get(s.it.group);
      if (!g) byGroup.set(s.it.group, (g = []));
      g.push(s);
    }
    const groups = [...byGroup.entries()].sort((a, b) => {
      const ia = GROUP_ORDER.indexOf(a[0]);
      const ib = GROUP_ORDER.indexOf(b[0]);
      if (q.trim()) {
        const ba = Math.max(...a[1].map((x) => x.score));
        const bb = Math.max(...b[1].map((x) => x.score));
        if (Math.abs(ba - bb) > 150) return bb - ba;
      }
      return (ia < 0 ? 99 : ia) - (ib < 0 ? 99 : ib);
    });
    const limit = q.trim() ? 40 : 8;
    return groups.map(([g, xs]) => ({ group: g, items: (q.trim() ? [...xs].sort((a, b) => b.score - a.score) : xs).slice(0, limit) }));
  }, [q]);

  const flat = results.flatMap((g) => g.items);
  useEffect(() => setHi(0), [q]);
  useEffect(() => {
    list.current?.querySelector(`[data-i="${hi}"]`)?.scrollIntoView({ block: 'nearest' });
  }, [hi]);

  const run = (i: number) => {
    const s = flat[i];
    if (!s || s.it.disabled) return;
    closePalette();
    requestAnimationFrame(() => s.it.run());
  };

  let idx = -1;
  return (
    <div class="up-palette-scrim" onPointerDown={(e) => e.target === e.currentTarget && closePalette()}>
      <div ref={box} class="up-palette" role="dialog" aria-label="Command palette">
        <div class="up-palette-input">
          <Icon name="search" size={16} />
          <input
            ref={input}
            value={q}
            placeholder="Search actions and layers"
            spellcheck={false}
            aria-label="Search"
            onInput={(e) => setQ((e.target as HTMLInputElement).value)}
            onKeyDown={(e) => {
              if (e.key === 'ArrowDown') {
                e.preventDefault();
                setHi(Math.min(flat.length - 1, hi + 1));
              } else if (e.key === 'ArrowUp') {
                e.preventDefault();
                setHi(Math.max(0, hi - 1));
              } else if (e.key === 'Enter') {
                e.preventDefault();
                run(hi);
              }
            }}
          />
          <Kbd keys="esc" />
        </div>
        <div ref={list} class="up-palette-list">
          {flat.length === 0 && <div class="up-palette-empty">Nothing matches “{q}”</div>}
          {results.map((g) => (
            <div class="up-palette-group">
              <div class="up-palette-heading">{g.group}</div>
              {g.items.map((s) => {
                idx++;
                const i = idx;
                return (
                  <div
                    data-i={i}
                    class={`up-palette-item ${i === hi ? 'is-hi' : ''} ${s.it.disabled ? 'is-disabled' : ''} ${s.it.tone === 'component' ? 'is-component' : ''}`}
                    onPointerMove={() => i !== hi && setHi(i)}
                    onClick={() => run(i)}
                  >
                    <Icon name={s.it.icon ?? 'command'} size={16} class="up-palette-icon" />
                    <span class="up-palette-label">
                      <Highlight text={s.it.label} marks={s.marks} />
                    </span>
                    {s.it.hint && <span class="up-palette-hint">{s.it.hint}</span>}
                    {s.it.shortcut && <Kbd keys={s.it.shortcut} />}
                  </div>
                );
              })}
            </div>
          ))}
        </div>
        <div class="up-palette-foot">
          <span><Kbd keys="up" /> <Kbd keys="down" /> to move</span>
          <span><Kbd keys="enter" /> to run</span>
          <span class="up-palette-foot-right"><Kbd keys="mod+k" /> to close</span>
        </div>
      </div>
    </div>
  );
}
