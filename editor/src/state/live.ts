import { store } from './store';

interface ChangeEvent {
  type?: string;
  path?: string;
  text?: string;
  by?: 'agent' | 'editor';
}

let es: EventSource | null = null;
let timer: ReturnType<typeof setTimeout> | null = null;
let idleTimer: ReturnType<typeof setTimeout> | null = null;
let lastSaved = '';
let wired = false;

function patchLive(p: Partial<ReturnType<typeof store.live.peek>>): void {
  store.live.value = { ...store.live.peek(), ...p };
}

export function parseFiles(j: unknown): string[] {
  const list = Array.isArray(j) ? j : (j as { files?: unknown[] })?.files ?? [];
  return list.map((f) => (typeof f === 'string' ? f : String((f as { path?: string; name?: string }).path ?? (f as { name?: string }).name ?? ''))).filter(Boolean);
}

export async function detectServed(): Promise<string[] | null> {
  if (document.querySelector('meta[name="underpaint-static"]')) return null;
  try {
    const r = await fetch('/api/files', { cache: 'no-store' });
    if (!r.ok || !(r.headers.get('content-type') ?? '').includes('json')) return null;
    return parseFiles(await r.json());
  } catch {
    return null;
  }
}

export async function openServedFile(path: string): Promise<boolean> {
  const r = await fetch(`/api/file?path=${encodeURIComponent(path)}`, { cache: 'no-store' });
  if (!r.ok) return false;
  const text = await r.text();
  const e = store.open(text, { path, key: `file:${path}`, name: path.split('/').pop() });
  if (!e) return false;
  lastSaved = e.doc.text() === text ? text : lastSaved;
  const u = new URL(location.href);
  u.searchParams.set('file', path);
  history.replaceState(null, '', u.toString());
  return true;
}

let adopting: Promise<void> | null = null;

function adoptFirst(): Promise<void> {
  if (store.active.peek()) return Promise.resolve();
  adopting ??= (async () => {
    const files = store.files.peek();
    const want = new URL(location.href).searchParams.get('file');
    const path = (want && files.includes(want) ? want : null) ?? files.find((f) => f.endsWith('.up'));
    if (path && (await openServedFile(path))) requestAnimationFrame(() => store.fitAll(false));
  })().finally(() => {
    adopting = null;
  });
  return adopting;
}

export function startLive(files: string[]): void {
  store.files.value = files;
  patchLive({ mode: 'served' });
  connect();
  if (wired) return;
  wired = true;
  const schedule = () => {
    if (store.live.peek().mode !== 'served') return;
    if (timer) clearTimeout(timer);
    timer = setTimeout(save, 350);
  };
  store.on('applied', schedule);
  store.on('undo', schedule);
  store.on('redo', schedule);
  window.addEventListener('beforeunload', () => {
    if (timer) {
      clearTimeout(timer);
      save();
    }
  });
}

function connect(): void {
  es?.close();
  es = new EventSource('/api/events');
  es.onopen = () => patchLive({ connected: true });
  es.onerror = () => patchLive({ connected: false });
  const onMsg = (ev: MessageEvent) => {
    let m: ChangeEvent;
    try {
      m = JSON.parse(ev.data) as ChangeEvent;
    } catch {
      return;
    }
    handle(m);
  };
  es.onmessage = onMsg;
  es.addEventListener('changed', onMsg as EventListener);
}

async function handle(m: ChangeEvent): Promise<void> {
  if (m.type && m.type !== 'changed') {
    if (m.type === 'files' || m.type === 'hello') {
      const f = await detectServed();
      if (f) {
        store.files.value = f;
        await adoptFirst();
      }
    }
    return;
  }
  if (!m.path) return;
  if (!store.files.peek().includes(m.path)) store.files.value = [...store.files.peek(), m.path];
  if (!store.active.peek()) await adoptFirst();
  const d = store.active.peek();
  if (!d || d.path !== m.path) return;
  let text = m.text;
  if (text == null) {
    const r = await fetch(`/api/file?path=${encodeURIComponent(m.path)}`, { cache: 'no-store' });
    if (!r.ok) return;
    text = await r.text();
  }
  if (m.by === 'editor' && text === lastSaved) return;
  if (text === lastSaved && text === d.doc.text()) return;
  if (timer) {
    clearTimeout(timer);
    timer = null;
  }
  lastSaved = text;
  store.replace(text, 'agent');
  store.markSaved(store.text());
  patchLive({ agentEditing: true, lastBy: 'agent', lastAt: Date.now() });
  if (idleTimer) clearTimeout(idleTimer);
  idleTimer = setTimeout(() => patchLive({ agentEditing: false }), 2600);
}

export async function save(): Promise<boolean> {
  timer = null;
  const d = store.active.peek();
  if (!d || !d.path) return false;
  const text = d.doc.text();
  if (text === lastSaved) return true;
  patchLive({ saving: true });
  try {
    const r = await fetch(`/api/file?path=${encodeURIComponent(d.path)}`, { method: 'PUT', body: text, headers: { 'content-type': 'text/plain; charset=utf-8' } });
    if (r.ok) {
      lastSaved = text;
      store.markSaved(text);
      patchLive({ lastBy: 'editor', lastAt: Date.now() });
      return true;
    }
    return false;
  } catch {
    return false;
  } finally {
    patchLive({ saving: false });
  }
}

export function stopLive(): void {
  es?.close();
  es = null;
  patchLive({ connected: false });
}
