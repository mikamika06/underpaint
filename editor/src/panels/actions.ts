import { store } from '../state/store';
import { toast } from '../ui';

const STEPS = [0.02, 0.05, 0.1, 0.125, 0.25, 0.333, 0.5, 0.667, 1, 1.5, 2, 3, 4, 6, 8, 12, 16, 32, 64, 128, 256];

export function run(id: string, fallback: () => void): void {
  if (!store.runAction(id)) fallback();
}

export function zoomStep(dir: number): void {
  run(dir > 0 ? 'zoom-in' : 'zoom-out', () => {
    const z = store.viewport.value.zoom;
    const t = dir > 0 ? STEPS.find((s) => s > z * 1.001) ?? 256 : [...STEPS].reverse().find((s) => s < z / 1.001) ?? 0.02;
    zoomTo(t);
  });
}

export function zoomTo(z: number): void {
  const { w, h } = store.canvasSize.value;
  store.zoomAt({ x: w / 2, y: h / 2 }, z);
}

export function zoom100(): void {
  run('zoom-100', () => zoomTo(1));
}

export function zoomFit(): void {
  run('zoom-fit', () => store.fitAll());
}

export function zoomSelection(): void {
  run('zoom-selection', () => store.fitSelection());
}

export function setTool(t: string): void {
  run(`tool-${t}`, () => store.setTool(t as Parameters<typeof store.setTool>[0]));
}

export function exportTargetNode(): number | null {
  const sel = store.selection.value[0];
  if (sel) return store.topFrameOf(sel)?.id ?? sel.id;
  const frames = store.tree.value?.frames ?? [];
  return frames[0] ?? null;
}

function openBlob(win: Window | null, html: string): void {
  const url = URL.createObjectURL(new Blob([html], { type: 'text/html' }));
  if (win) win.location.href = url;
  else window.open(url, '_blank', 'noopener');
  setTimeout(() => URL.revokeObjectURL(url), 60_000);
}

export async function runCode(): Promise<void> {
  const node = exportTargetNode();
  if (node == null) {
    toast('Nothing to run: this page has no screens', { kind: 'error' });
    return;
  }
  const win = window.open('about:blank', '_blank');
  let res = store.exportCode(node, 'html-inline');
  for (let round = 0; round < 3 && res?.pending; round++) {
    await Promise.race([res.pending, new Promise((r) => setTimeout(r, 8000))]);
    res = store.exportCode(node, 'html-inline');
  }
  const file = res?.files.find((f) => f.path.endsWith('.html')) ?? res?.files[0];
  const d = store.active.value;
  if (store.live.value.mode === 'served' && d?.path) {
    try {
      const r = await fetch(`/api/export?path=${encodeURIComponent(d.path)}&node=${node}&target=html`, { method: 'POST' });
      if (r.ok) {
        const body = (await r.json()) as { files?: (string | { path: string })[] };
        const paths = (body.files ?? []).map((f) => (typeof f === 'string' ? f : f.path));
        const html = paths.find((p) => p.endsWith('.html'));
        if (html && win) {
          win.location.href = `/api/asset?src=${encodeURIComponent(html)}`;
          return;
        }
      }
    } catch {}
  }
  if (!file) {
    win?.close();
    toast('The core cannot export HTML yet', { kind: 'error' });
    return;
  }
  openBlob(win, file.text);
}
