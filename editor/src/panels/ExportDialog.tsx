import { signal } from '@preact/signals';
import { useEffect, useMemo, useRef, useState } from 'preact/hooks';
import { store } from '../state/store';
import { Button, Icon, Segmented, Select, toast, type IconName } from '../ui';
import { exportTargetNode } from './actions';
import { zip } from './zip';
import './export.css';

export const exportOpen = signal(false);

export function openExport(): void {
  if (!store.active.value) return;
  exportOpen.value = true;
}

type Format = 'png' | 'svg' | 'html' | 'react' | 'swiftui' | 'up';

const FORMATS: { id: Format; label: string; icon: IconName; note: string }[] = [
  { id: 'png', label: 'PNG', icon: 'image', note: 'Bitmap at 1x, 2x or 3x' },
  { id: 'svg', label: 'SVG', icon: 'pen-tool', note: 'Vector, text as outlines' },
  { id: 'html', label: 'HTML', icon: 'code', note: 'One page with its CSS' },
  { id: 'react', label: 'React', icon: 'braces', note: 'Component with Tailwind' },
  { id: 'swiftui', label: 'SwiftUI', icon: 'smartphone', note: 'A SwiftUI view' },
  { id: 'up', label: '.up source', icon: 'file-text', note: 'The document text' },
];

function screens(): { id: number; name: string; w: number; h: number }[] {
  const t = store.tree.value;
  if (!t) return [];
  return t.frames.map((id) => t.nodes.find((n) => n.id === id)).filter((n): n is NonNullable<typeof n> => !!n).map((n) => ({ id: n.id, name: n.name ?? n.kind, w: n.w, h: n.h }));
}

function download(name: string, data: Uint8Array | string, type: string): void {
  const blob = new Blob([typeof data === 'string' ? data : data.slice().buffer], { type });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = name;
  a.rel = 'noopener';
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 30_000);
}

function slug(s: string): string {
  return s.replace(/[^\w.-]+/g, '-').replace(/^-+|-+$/g, '') || 'screen';
}

function available(f: Format): boolean {
  if (f === 'up') return true;
  const node = exportTargetNode();
  if (node == null) return false;
  if (f === 'png') return !!store.active.value?.doc.png;
  if (f === 'svg') return false;
  const r = store.exportCode(node, f);
  return !!r && r.files.length > 0;
}

async function serverExport(node: number, target: string, scale: number): Promise<string[] | null> {
  const d = store.active.value;
  if (store.live.value.mode !== 'served' || !d?.path) return null;
  try {
    const r = await fetch(`/api/export?path=${encodeURIComponent(d.path)}&node=${node}&target=${target}${target === 'png' ? `&scale=${scale}` : ''}`, { method: 'POST' });
    if (!r.ok) return null;
    const body = (await r.json()) as { files?: (string | { path: string })[] };
    return (body.files ?? []).map((f) => (typeof f === 'string' ? f : f.path));
  } catch {
    return null;
  }
}

export async function runExport(node: number, format: Format, scale: number): Promise<boolean> {
  const sc = screens().find((s) => s.id === node);
  const name = slug(sc?.name ?? store.rnode({ id: node })?.name ?? 'screen');
  const doc = store.active.value;
  if (!doc) return false;
  if (format === 'up') {
    download(doc.name.endsWith('.up') ? doc.name : `${doc.name}.up`, doc.doc.text(), 'text/plain');
    toast(`Downloaded ${doc.name}`, { kind: 'success' });
    return true;
  }
  const written = await serverExport(node, format, scale);
  if (written && written.length) {
    toast(`Wrote ${written.length === 1 ? written[0] : `${written.length} files to ${written[0].split('/').slice(0, -1).join('/') || 'export/'}`}`, { kind: 'success' });
    return true;
  }
  if (format === 'png') {
    const bytes = store.png(node, scale);
    if (!bytes || !bytes.length) {
      toast('The core could not render this screen', { kind: 'error' });
      return false;
    }
    const file = `${name}${scale === 1 ? '' : `@${scale}x`}.png`;
    download(file, bytes, 'image/png');
    toast(`Downloaded ${file}`, { kind: 'success' });
    return true;
  }
  let res = store.exportCode(node, format);
  for (let round = 0; round < 3 && res?.pending; round++) {
    await Promise.race([res.pending, new Promise((r) => setTimeout(r, 8000))]);
    res = store.exportCode(node, format);
  }
  if (!res || !res.files.length) {
    toast(`${format.toUpperCase()} export is not in this build yet`, { kind: 'error' });
    return false;
  }
  if (res.files.length === 1 && !res.assets?.length) {
    const f = res.files[0];
    const file = f.path.split('/').pop() ?? f.path;
    download(file, f.text, 'text/plain');
    toast(`Downloaded ${file}`, { kind: 'success' });
    return true;
  }
  const entries: { path: string; data: Uint8Array | string }[] = [...res.files.map((f) => ({ path: f.path, data: f.text })), ...(res.assets ?? []).map((f) => ({ path: f.path, data: f.bytes }))];
  const nested = entries.every((f) => f.path.startsWith(`${name}/`));
  const z = zip(entries.map((f) => ({ path: nested ? f.path : `${name}/${f.path.replace(/^\/+/, '')}`, data: f.data })));
  download(`${name}-${format}.zip`, z, 'application/zip');
  toast(`Downloaded ${name}-${format}.zip with ${entries.length} files`, { kind: 'success' });
  return true;
}

function Preview({ node }: { node: number | null }) {
  const [url, setUrl] = useState<string | null>(null);
  const v = store.version.value;
  const mode = store.mode.value;
  useEffect(() => {
    setUrl(null);
    if (node == null) return;
    const sc = screens().find((s) => s.id === node);
    const scale = sc ? Math.min(2, 560 / Math.max(sc.w, sc.h, 1)) : 1;
    let bytes: Uint8Array | null = null;
    try {
      bytes = store.png(node, scale);
    } catch {
      bytes = null;
    }
    if (!bytes || !bytes.length) return;
    const u = URL.createObjectURL(new Blob([bytes.slice().buffer], { type: 'image/png' }));
    setUrl(u);
    return () => URL.revokeObjectURL(u);
  }, [node, v, mode]);
  const sc = node != null ? screens().find((s) => s.id === node) : null;
  return (
    <div class="up-exp-preview">
      {url ? <img src={url} alt={`Preview of ${sc?.name ?? 'the screen'}`} /> : <div class="up-exp-ph"><Icon name="frame" size={20} /><span>{sc?.name ?? 'No screen'}</span></div>}
    </div>
  );
}

export function ExportDialogHost() {
  const open = exportOpen.value;
  const [format, setFormat] = useState<Format>('png');
  const [scale, setScale] = useState('2');
  const [node, setNode] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);
  const dialog = useRef<HTMLDivElement>(null);
  const list = useMemo(() => (open ? screens() : []), [open, store.version.value, store.page.value]);
  useEffect(() => {
    if (!open) return;
    setNode(exportTargetNode());
    requestAnimationFrame(() => dialog.current?.querySelector<HTMLElement>('[data-autofocus]')?.focus());
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.stopPropagation();
        exportOpen.value = false;
      }
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, [open]);
  if (!open) return null;
  const sc = list.find((s) => s.id === node);
  const avail = Object.fromEntries(FORMATS.map((f) => [f.id, available(f.id)])) as Record<Format, boolean>;
  const fmt = avail[format] ? format : 'png';
  const served = store.live.value.mode === 'served';
  const k = Number(scale);
  const fileName = fmt === 'png' ? `${slug(sc?.name ?? 'screen')}${k === 1 ? '' : `@${k}x`}.png` : fmt === 'up' ? store.active.value?.name ?? 'document.up' : fmt === 'svg' ? `${slug(sc?.name ?? 'screen')}.svg` : `${slug(sc?.name ?? 'screen')}-${fmt}${served ? '/' : '.zip'}`;
  return (
    <div class="up-exp-scrim" onPointerDown={(e) => e.target === e.currentTarget && (exportOpen.value = false)}>
      <div ref={dialog} class="up-exp" role="dialog" aria-modal="true" aria-label="Export">
        <header class="up-exp-head">
          <span>Export</span>
          <Button icon="x" tip="Close" kbd="esc" onClick={() => (exportOpen.value = false)} />
        </header>
        <div class="up-exp-body">
          <Preview node={node} />
          <div class="up-exp-side">
            {list.length > 1 && (
              <label class="up-exp-field">
                <span>Screen</span>
                <Select
                  value={node != null ? String(node) : null}
                  icon="frame"
                  options={list.map((s) => ({ value: String(s.id), label: s.name, hint: `${Math.round(s.w)} × ${Math.round(s.h)}` }))}
                  onChange={(v) => setNode(Number(v))}
                />
              </label>
            )}
            <div class="up-exp-field">
              <span>Format</span>
              <div class="up-exp-formats" role="radiogroup" aria-label="Format">
                {FORMATS.map((f) => (
                  <button
                    type="button"
                    role="radio"
                    aria-checked={fmt === f.id}
                    disabled={!avail[f.id]}
                    class={`up-exp-format ${fmt === f.id ? 'is-on' : ''}`}
                    data-format={f.id}
                    data-autofocus={fmt === f.id ? '' : undefined}
                    data-tip={avail[f.id] ? f.note : 'Not in this build yet'}
                    onClick={() => setFormat(f.id)}
                  >
                    <Icon name={f.icon} size={16} />
                    <span>{f.label}</span>
                  </button>
                ))}
              </div>
            </div>
            {fmt === 'png' && (
              <div class="up-exp-field">
                <span>Scale</span>
                <Segmented
                  full
                  value={scale}
                  label="Scale"
                  options={[
                    { value: '1', label: '1x' },
                    { value: '2', label: '2x' },
                    { value: '3', label: '3x' },
                  ]}
                  onChange={setScale}
                />
              </div>
            )}
            <div class="up-exp-file">
              <Icon name={served && fmt !== 'up' ? 'folder' : 'download'} size={14} />
              <span class="up-mono">{served && fmt !== 'up' ? `export/${slug(sc?.name ?? 'screen')}/` : fileName}</span>
              {fmt === 'png' && sc && <span class="up-exp-dim up-num">{Math.round(sc.w * k)} × {Math.round(sc.h * k)}</span>}
            </div>
          </div>
        </div>
        <footer class="up-exp-foot">
          <span class="up-exp-where">{served ? 'Writes next to the document on disk' : 'Downloads to this computer'}</span>
          <Button variant="secondary" onClick={() => (exportOpen.value = false)}>
            Cancel
          </Button>
          <Button
            variant="primary"
            icon={busy ? 'loader-circle' : 'download'}
            disabled={busy || node == null}
            data-export-go=""
            onClick={async () => {
              if (node == null) return;
              setBusy(true);
              const ok = await runExport(node, fmt, k);
              setBusy(false);
              if (ok) exportOpen.value = false;
            }}
          >
            Export {fmt === 'up' ? 'source' : FORMATS.find((f) => f.id === fmt)?.label}
          </Button>
        </footer>
      </div>
    </div>
  );
}
