import { signal, effect, computed } from '@preact/signals';
import './tokens.css';
import './base.css';

export type ChromeTheme = 'system' | 'light' | 'dark';

const KEY = 'underpaint.theme';

function readPref(): ChromeTheme {
  try {
    const v = localStorage.getItem(KEY);
    if (v === 'light' || v === 'dark' || v === 'system') return v;
  } catch {}
  return 'system';
}

const media = typeof matchMedia === 'function' ? matchMedia('(prefers-color-scheme: dark)') : null;
const systemDark = signal(media?.matches ?? false);
media?.addEventListener('change', (e) => (systemDark.value = e.matches));

export const themePref = signal<ChromeTheme>(readPref());
export const theme = computed<'light' | 'dark'>(() =>
  themePref.value === 'system' ? (systemDark.value ? 'dark' : 'light') : themePref.value,
);

export function setTheme(t: ChromeTheme): void {
  themePref.value = t;
  try {
    localStorage.setItem(KEY, t);
  } catch {}
}

export function toggleTheme(): void {
  setTheme(theme.value === 'dark' ? 'light' : 'dark');
}

effect(() => {
  const t = theme.value;
  if (typeof document !== 'undefined') {
    document.documentElement.dataset.theme = t;
    window.dispatchEvent(new CustomEvent('underpaint:theme', { detail: t }));
  }
});

export function cssVar(name: string): string {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim();
}
