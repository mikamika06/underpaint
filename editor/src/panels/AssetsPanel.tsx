import { signal, computed } from '@preact/signals';
import { useEffect, useRef, useState } from 'preact/hooks';
import { store } from '../state/store';
import { Icon, Button, Segmented, Popover, ColorPicker, NumberField, Section, ICON_NAMES, fuzzy, toast, type IconName } from '../ui';
import { components, tokenItems, styleItems, modes, modeIndex, resolveColor, resolveValue, docJson, kitLibrary, type ComponentJson } from './model';
import { paramsOf } from './design/Instance';
import { insertSource } from './commands';
import './assets.css';

const query = signal('');
const iconSet = signal<'lucide' | 'phosphor'>('lucide');

interface Tile {
  key: string;
  label: string;
  source: string;
}

function variantsOf(c: ComponentJson): Tile[] {
  const vs = paramsOf(c).filter((p) => p.kind === 'variant');
  if (!vs.length) return [{ key: c.name, label: c.name, source: c.name }];
  const [a, b] = vs;
  const out: Tile[] = [];
  for (const va of a.values) {
    for (const vb of b ? b.values : [null]) {
      const props = [va === a.def ? null : `${a.name}=${va}`, b && vb && vb !== b.def ? `${b.name}=${vb}` : null].filter(Boolean);
      out.push({ key: `${c.name}:${va}:${vb ?? ''}`, label: [va, vb].filter(Boolean).join(' · '), source: [c.name, ...props].join(' ') });
      if (out.length >= 12) return out;
    }
  }
  return out;
}

const previews = signal<Map<string, string>>(new Map());
const previewBg = signal('#FFFFFF');
const previewHash = signal<Map<string, number>>(new Map());

function hashBytes(b: Uint8Array): number {
  let h = 2166136261;
  for (let i = 0; i < b.length; i++) h = Math.imul(h ^ b[i], 16777619);
  return h >>> 0;
}

function docBg(): string {
  const hasBg = tokenItems.value.some((t) => t.name === 'bg');
  const raw = hasBg ? resolveColor('$bg', modeIndex()) : '#FFFFFF';
  return /^#[0-9a-fA-F]{6}([0-9a-fA-F]{2})?$/.test(raw) ? raw.slice(0, 7) : '#FFFFFF';
}

function fillsWidth(name: string): boolean {
  const c = components.value.find((x) => x.name === name);
  const props = (c?.root as { props?: [string, string][] } | undefined)?.props ?? [];
  return props.some(([k, v]) => k === 'w' && v === 'fill');
}
let previewKey = '';
let previewTimer: ReturnType<typeof setTimeout> | null = null;

function buildPreviews(): void {
  const core = store.core.value;
  const d = store.active.value;
  if (!core || !d) return;
  const tiles = components.value.flatMap((c) => variantsOf(c));
  if (!tiles.length) {
    previews.value = new Map();
    return;
  }
  const bg = docBg();
  const body = tiles
    .map((t, i) => `    row __w${i} pad=8 fill=${bg}\n      ${t.source}${fillsWidth(t.source.split(' ')[0]) ? ' w=240' : ''}`)
    .join('\n');
  const text = `${d.doc.text().replace(/\s*$/, '')}\npage "__assets"\n  screen __assets w=640 h=hug x=0 y=0 fill=${bg}\n    col __tiles gap=12 pad=12 align=start\n${body.replace(/^/gm, '  ')}\n`;
  let doc: ReturnType<typeof core.open> | null = null;
  const urls = new Map<string, string>();
  const hashes = new Map<string, number>();
  try {
    doc = core.open(text);
    const page = doc.pages().find((p) => p.name === '__assets');
    if (!page || !doc.png) return;
    const tree = doc.renderTree(page.id, store.mode.value);
    tiles.forEach((t, i) => {
      const n = tree.nodes.find((x) => !x.sub && x.name === `__w${i}`);
      if (!n) return;
      const bytes = doc!.png!(n.id, 2);
      if (!bytes || !bytes.length) return;
      urls.set(t.key, URL.createObjectURL(new Blob([bytes.slice().buffer], { type: 'image/png' })));
      hashes.set(t.key, hashBytes(bytes));
    });
  } catch {
    return;
  } finally {
    doc?.close?.();
  }
  for (const u of previews.value.values()) URL.revokeObjectURL(u);
  previews.value = urls;
  previewHash.value = hashes;
  previewBg.value = bg;
}

function schedulePreviews(): void {
  store.version.value;
  const own = docJson.value;
  const key = JSON.stringify([store.activeKey.value, store.mode.value, own?.uses, own?.tokens, own?.styles, own?.components, kitLibrary.value]);
  if (key === previewKey) return;
  previewKey = key;
  if (previewTimer) clearTimeout(previewTimer);
  previewTimer = setTimeout(() => {
    previewTimer = null;
    buildPreviews();
  }, 200);
}

function drag(e: DragEvent, source: string): void {
  e.dataTransfer?.setData('application/x-underpaint-insert', JSON.stringify({ source }));
  e.dataTransfer?.setData('text/plain', source);
  if (e.dataTransfer) e.dataTransfer.effectAllowed = 'copy';
}

function KitTag() {
  return (
    <span class="up-as-kit" title="From the built-in kit, read-only">
      kit
    </span>
  );
}

function ComponentSet({ c, q }: { c: ComponentJson; q: string }) {
  const all = variantsOf(c).filter((t) => !q || fuzzy(q, `${c.name} ${t.label}`));
  const [open, setOpen] = useState(true);
  if (!all.length) return null;
  const pv = previews.value;
  const hs = previewHash.value;
  const seen = new Map<number, Tile>();
  const same = new Map<string, string[]>();
  const tiles = all.filter((t) => {
    const h = hs.get(t.key);
    if (h == null) return true;
    const first = seen.get(h);
    if (!first) {
      seen.set(h, t);
      return true;
    }
    same.set(first.key, [...(same.get(first.key) ?? []), t.label]);
    return false;
  });
  return (
    <div class="up-as-set" data-kit={c.kit || undefined}>
      <button type="button" class="up-as-set-head" onClick={() => setOpen(!open)} aria-expanded={open}>
        <Icon name={open ? 'chevron-down' : 'chevron-right'} size={12} class="up-as-chev" />
        <Icon name="component" size={14} class="up-as-comp" />
        <span class="up-as-set-name">{c.name}</span>
        {c.kit && <KitTag />}
        <span class="up-as-count up-num">{all.length}</span>
      </button>
      {open && (
        <div class="up-as-tiles">
          {tiles.map((t) => (
            <button
              type="button"
              class="up-as-tile"
              draggable
              data-source={t.source}
              data-tip={`Insert ${t.source}`}
              onDragStart={(e) => drag(e as DragEvent, t.source)}
              onClick={() => insertSource(t.source)}
            >
              <span class="up-as-tile-art" style={pv.get(t.key) ? { background: previewBg.value } : undefined}>{pv.get(t.key) ? <img src={pv.get(t.key)} alt="" draggable={false} /> : <span class="up-as-tile-ph">{c.name}</span>}</span>
              <span class="up-as-tile-label">{t.label}</span>
              {same.has(t.key) && (
                <span class="up-as-tile-same" title={same.get(t.key)!.join(', ')}>
                  +{same.get(t.key)!.length} look the same
                </span>
              )}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

let knownIcons: { core: unknown; names: string[] } | null = null;

function probeIcons(): string[] {
  const names = ICON_NAMES.filter((n) => n !== 'github');
  const core = store.core.value;
  if (!core) return names;
  if (knownIcons?.core === core) return knownIcons.names;
  let d: ReturnType<typeof core.open> | null = null;
  let known = names;
  try {
    d = core.open(`screen __icons w=400 h=hug\n  col __i\n${names.map((n) => `    icon "${n}" size=16`).join('\n')}\n`);
    const page = d.pages()[0];
    const nodes = d.renderTree(page.id, null).nodes.filter((n) => n.kind === 'icon');
    if (nodes.length === names.length) known = names.filter((_, i) => !nodes[i].shape?.missing);
  } catch {
  } finally {
    d?.close?.();
  }
  knownIcons = { core, names: known };
  return known;
}

const ICON_LIST = computed(() => probeIcons());

function Icons({ q }: { q: string }) {
  const core = store.core.value;
  const set = iconSet.value;
  store.version.value;
  const fromCore = core?.icons ? core.icons(`${set === 'phosphor' ? 'ph:' : 'lucide:'}${q}`) : null;
  const local = set === 'lucide' ? ICON_LIST.value.filter((n) => !q || fuzzy(q, n)).slice(0, 96) : [];
  const names = fromCore ? fromCore.slice(0, 96).map((i) => i.name) : local;
  const art = new Map((fromCore ?? []).map((i) => [i.name, i.svg]));
  return (
    <>
      <div class="up-as-iconbar">
        <Segmented
          full
          value={set}
          label="Icon set"
          options={[
            { value: 'lucide', label: 'Lucide' },
            { value: 'phosphor', label: 'Phosphor' },
          ]}
          onChange={(v) => (iconSet.value = v)}
        />
      </div>
      {names.length ? (
        <div class="up-as-icons">
          {names.map((n) => {
            const src = `icon "${n}" size=24`;
            return (
              <button type="button" class="up-as-icon" draggable data-tip={n} data-source={src} onDragStart={(e) => drag(e as DragEvent, src)} onClick={() => insertSource(src)}>
                {art.get(n) ? <span class="up-as-icon-art" dangerouslySetInnerHTML={{ __html: art.get(n)! }} /> : ICON_LIST.value.includes(n) ? <Icon name={n as IconName} size={18} /> : <span class="up-as-icon-txt">{n.slice(0, 2)}</span>}
              </button>
            );
          })}
        </div>
      ) : (
        <p class="up-as-note">{set === 'phosphor' ? 'Write icon "ph:name" in a document; this build browses Lucide only.' : `No icons match “${q}”`}</p>
      )}
    </>
  );
}

function KitToken({ name, values }: { name: string; values: string[] }) {
  const raw = values[modeIndex()] ?? values[0] ?? '';
  const value = resolveValue(raw, modeIndex());
  const hex = resolveColor(raw, modeIndex());
  const color = !/^-?\d+(\.\d+)?$/.test(value);
  return (
    <div class="up-as-token" data-token={name} data-kit title={`${name} comes from the kit and is read-only`}>
      {color ? (
        <span class="up-as-swatch up-checker">
          <i style={{ background: hex }} />
        </span>
      ) : (
        <span class="up-as-numicon">
          <Icon name="hash" size={12} />
        </span>
      )}
      <span class="up-as-token-name">{name}</span>
      <KitTag />
      <span class="up-as-token-val up-mono">{color ? hex.replace('#', '') : value}</span>
    </div>
  );
}

function ColorToken({ name, values }: { name: string; values: string[] }) {
  const ref = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);
  const ms = modes.value;
  const i = modeIndex();
  const raw = values[i] ?? values[0] ?? '';
  const hex = resolveColor(raw, i);
  const mode = ms.length ? ms[Math.min(i, ms.length - 1)] : undefined;
  return (
    <div class="up-as-token" data-token={name}>
      <button ref={ref} type="button" class="up-as-swatch up-checker" onClick={() => setOpen(!open)} aria-label={`Edit ${name}`}>
        <i style={{ background: hex }} />
      </button>
      <span class="up-as-token-name">{name}</span>
      <span class="up-as-token-val up-mono">{raw.startsWith('$') ? raw : hex.replace('#', '')}</span>
      <Popover open={open} anchor={ref.current} onClose={() => setOpen(false)} placement="left-start" offset={12} class="up-as-pop" label={`Edit ${name}`}>
        <div class="up-pop-head">
          <span>
            ${name}
            {values.length > 1 && mode ? <span class="up-as-mode"> · {mode}</span> : null}
          </span>
          <Button icon="x" tip="Close" onClick={() => setOpen(false)} />
        </div>
        <div class="up-as-pop-body">
          <ColorPicker
            value={hex}
            onChange={(h, phase) => {
              const res = store.apply([{ op: 'token', name, value: h, ...(values.length > 1 && mode ? { mode } : {}) }], { merge: phase === 'live' ? `token:${name}` : null });
              if (!res.ok) toast(res.errors[0]?.message ?? 'Could not change the token', { kind: 'error' });
            }}
          />
        </div>
      </Popover>
    </div>
  );
}

function NumberToken({ name, values }: { name: string; values: string[] }) {
  const i = modeIndex();
  const raw = values[i] ?? values[0] ?? '';
  const v = parseFloat(resolveValue(raw, i));
  return (
    <div class="up-as-token" data-token={name}>
      <span class="up-as-numicon">
        <Icon name="hash" size={12} />
      </span>
      <span class="up-as-token-name">{name}</span>
      <NumberField value={Number.isFinite(v) ? v : null} width={64} min={0} onChange={(n, phase) => store.apply([{ op: 'token', name, value: String(n) }], { merge: phase === 'live' ? `token:${name}` : null })} />
    </div>
  );
}

function Tokens({ q }: { q: string }) {
  const ms = modes.value;
  const items = tokenItems.value.filter((t) => !q || fuzzy(q, t.name));
  const colors = items.filter((t) => /^#|^\$|^(white|black|transparent)$/i.test(resolveValue(t.values[0] ?? '')) && resolveColor(t.values[0] ?? '').startsWith('#'));
  const nums = items.filter((t) => /^-?\d+(\.\d+)?$/.test(resolveValue(t.values[0] ?? '')));
  const styles = styleItems.value.filter((s) => !q || fuzzy(q, s.name));
  return (
    <>
      {ms.length > 1 && (
        <div class="up-as-iconbar">
          <Segmented full value={store.mode.value ?? ms[0]} label="Mode" options={ms.map((m) => ({ value: m, label: m[0].toUpperCase() + m.slice(1) }))} onChange={(m) => store.setMode(m)} />
        </div>
      )}
      {colors.map((t) => (
        t.kit ? <KitToken name={t.name} values={t.values} /> : <ColorToken name={t.name} values={t.values} />
      ))}
      {nums.map((t) => (
        t.kit ? <KitToken name={t.name} values={t.values} /> : <NumberToken name={t.name} values={t.values} />
      ))}
      {styles.length > 0 && <div class="up-as-sub">Styles</div>}
      {styles.map((s) => (
        <div class="up-as-token" data-style={s.name} data-kit={s.kit || undefined}>
          <span class="up-as-numicon">
            <Icon name="swatch-book" size={12} />
          </span>
          <span class="up-as-token-name">{s.name}</span>
          {s.kit && <KitTag />}
          <span class="up-as-token-val up-mono">{s.props.map(([k, v]) => `${k}=${v}`).join(' ')}</span>
        </div>
      ))}
      {!colors.length && !nums.length && !styles.length && <p class="up-as-note">{q ? `No tokens match “${q}”` : 'This document has no tokens yet'}</p>}
    </>
  );
}

export function AssetsPanel() {
  const q = query.value.trim();
  const comps = components.value;
  const ref = useRef<HTMLInputElement>(null);
  useEffect(() => {
    schedulePreviews();
  });
  const imgs = store.core.value?.images?.(q) ?? [];
  return (
    <div class="up-assets">
      <div class="up-as-search">
        <Icon name="search" size={14} />
        <input ref={ref} value={query.value} placeholder="Search assets" spellcheck={false} onInput={(e) => (query.value = (e.target as HTMLInputElement).value)} onKeyDown={(e) => e.key === 'Escape' && (query.value = '')} />
        {query.value && <Button icon="x" size="sm" tip="Clear" onClick={() => (query.value = '')} />}
      </div>
      <div class="up-as-body">
        <Section title="Components" collapsible empty={!comps.length && !q}>
          {comps.map((c) => (
            <ComponentSet c={c} q={q} />
          ))}
          {!comps.length && <p class="up-as-note">No components in this document</p>}
        </Section>
        <Section title="Tokens and styles" collapsible>
          <Tokens q={q} />
        </Section>
        <Section title="Icons" collapsible>
          <Icons q={q} />
        </Section>
        <Section title="Images" collapsible defaultOpen={imgs.length > 0}>
          {imgs.length ? (
            <div class="up-as-images">
              {imgs.slice(0, 24).map((im) => {
                const src = `image "${im.src}" w=160 h=120 alt=""`;
                return (
                  <button type="button" class="up-as-image" draggable data-tip={im.src} onDragStart={(e) => drag(e as DragEvent, src)} onClick={() => insertSource(src)}>
                    <img src={store.live.value.mode === 'served' ? `/api/asset?src=${encodeURIComponent(im.src)}` : `library/${im.src.slice(4)}.jpg`} alt="" loading="lazy" />
                  </button>
                );
              })}
            </div>
          ) : (
            <p class="up-as-note">Drop PNG, JPEG or WebP files on the canvas to place them.</p>
          )}
        </Section>
      </div>
    </div>
  );
}
