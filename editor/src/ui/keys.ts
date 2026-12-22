export const isMac = typeof navigator !== 'undefined' && /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent);

const MAC: Record<string, string> = { mod: '⌘', cmd: '⌘', ctrl: '⌃', alt: '⌥', opt: '⌥', shift: '⇧', enter: '↵', backspace: '⌫', delete: '⌫', esc: 'Esc', up: '↑', down: '↓', left: '←', right: '→', tab: '⇥', space: 'Space' };
const PC: Record<string, string> = { mod: 'Ctrl', cmd: 'Ctrl', ctrl: 'Ctrl', alt: 'Alt', opt: 'Alt', shift: 'Shift', enter: 'Enter', backspace: 'Backspace', delete: 'Del', esc: 'Esc', up: '↑', down: '↓', left: '←', right: '→', tab: 'Tab', space: 'Space' };

export function keyParts(shortcut: string): string[] {
  const map = isMac ? MAC : PC;
  return shortcut
    .split('+')
    .map((p) => p.trim())
    .filter(Boolean)
    .map((p) => map[p.toLowerCase()] ?? (p.length === 1 ? p.toUpperCase() : p));
}

export function formatShortcut(shortcut: string): string {
  return keyParts(shortcut).join(isMac ? '' : '+');
}

export function matchShortcut(e: KeyboardEvent, shortcut: string): boolean {
  const parts = shortcut.toLowerCase().split('+').map((s) => s.trim());
  const key = parts[parts.length - 1];
  const want = new Set(parts.slice(0, -1));
  const mod = isMac ? e.metaKey : e.ctrlKey;
  if (want.has('mod') !== mod) return false;
  if (want.has('shift') !== e.shiftKey) return false;
  if ((want.has('alt') || want.has('opt')) !== e.altKey) return false;
  if (!isMac && want.has('ctrl') && !e.ctrlKey) return false;
  const k = e.key.toLowerCase();
  if (key === 'space') return k === ' ';
  if (key === 'esc') return k === 'escape';
  if (key === 'delete') return k === 'delete' || k === 'backspace';
  return k === key || e.code.toLowerCase() === `key${key}` || e.code.toLowerCase() === `digit${key}`;
}

export function isTypingTarget(t: EventTarget | null): boolean {
  const el = t as HTMLElement | null;
  if (!el || !el.tagName) return false;
  return el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.isContentEditable;
}
