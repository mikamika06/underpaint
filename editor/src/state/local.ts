import { store } from './store';

const PREFIX = 'underpaint:file:';
const LAST = 'underpaint:last';
let timer: ReturnType<typeof setTimeout> | null = null;
let wired = false;

export function localFiles(): string[] {
  const out: string[] = [];
  for (let i = 0; i < localStorage.length; i++) {
    const k = localStorage.key(i);
    if (k && k.startsWith(PREFIX)) out.push(k.slice(PREFIX.length));
  }
  return out.sort();
}

export function readLocal(name: string): string | null {
  try {
    return localStorage.getItem(PREFIX + name);
  } catch {
    return null;
  }
}

export function lastLocal(): string | null {
  try {
    return localStorage.getItem(LAST);
  } catch {
    return null;
  }
}

export function saveLocal(): void {
  timer = null;
  const d = store.active.peek();
  if (!d) return;
  try {
    const text = d.doc.text();
    localStorage.setItem(PREFIX + d.name, text);
    localStorage.setItem(LAST, d.name);
    store.markSaved(text);
  } catch {
    store.emit('error', { message: 'could not save to local storage' });
  }
}

export function wireLocal(): void {
  if (wired) return;
  wired = true;
  const schedule = () => {
    if (store.live.peek().mode !== 'static') return;
    if (timer) clearTimeout(timer);
    timer = setTimeout(saveLocal, 400);
  };
  store.on('applied', schedule);
  store.on('undo', schedule);
  store.on('redo', schedule);
  store.on('opened', schedule);
}

export function download(name?: string): void {
  const d = store.active.peek();
  if (!d) return;
  const blob = new Blob([d.doc.text()], { type: 'text/plain;charset=utf-8' });
  const a = document.createElement('a');
  a.href = URL.createObjectURL(blob);
  a.download = name ?? (d.name.endsWith('.up') ? d.name : `${d.name}.up`);
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
}
