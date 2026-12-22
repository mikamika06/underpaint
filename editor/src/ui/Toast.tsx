import { signal } from '@preact/signals';
import { Icon, type IconName } from './Icon';
import './toast.css';

export interface ToastItem {
  id: number;
  message: string;
  kind: 'info' | 'success' | 'error' | 'warning';
  action?: { label: string; run: () => void };
  leaving?: boolean;
}

export const toasts = signal<ToastItem[]>([]);
let seq = 0;

const ICON: Record<ToastItem['kind'], IconName> = {
  info: 'info',
  success: 'circle-check',
  error: 'octagon-alert',
  warning: 'triangle-alert',
};

export function toast(message: string, opts: { kind?: ToastItem['kind']; action?: ToastItem['action']; ms?: number } = {}): number {
  const id = ++seq;
  const item: ToastItem = { id, message, kind: opts.kind ?? 'info', action: opts.action };
  toasts.value = [...toasts.value.slice(-2), item];
  window.setTimeout(() => dismissToast(id), opts.ms ?? 4000);
  return id;
}

export function dismissToast(id: number): void {
  if (!toasts.value.some((t) => t.id === id)) return;
  toasts.value = toasts.value.map((t) => (t.id === id ? { ...t, leaving: true } : t));
  window.setTimeout(() => (toasts.value = toasts.value.filter((t) => t.id !== id)), 160);
}

export function ToastHost() {
  const list = toasts.value;
  if (!list.length) return null;
  return (
    <div class="up-toasts" role="status" aria-live="polite">
      {list.map((t) => (
        <div key={t.id} class={`up-toast kind-${t.kind} ${t.leaving ? 'is-leaving' : ''}`}>
          <Icon name={ICON[t.kind]} size={16} class="up-toast-icon" />
          <span class="up-toast-msg">{t.message}</span>
          {t.action && (
            <button
              type="button"
              class="up-toast-action"
              onClick={() => {
                t.action!.run();
                dismissToast(t.id);
              }}
            >
              {t.action.label}
            </button>
          )}
          <button type="button" class="up-toast-x" aria-label="Dismiss" onClick={() => dismissToast(t.id)}>
            <Icon name="x" size={14} />
          </button>
        </div>
      ))}
    </div>
  );
}
