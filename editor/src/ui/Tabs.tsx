import type { ComponentChildren } from 'preact';
import './tabs.css';

export interface TabsProps<T extends string> {
  value: T;
  tabs: { value: T; label: string; badge?: ComponentChildren }[];
  onChange: (v: T) => void;
  trailing?: ComponentChildren;
  class?: string;
}

export function Tabs<T extends string>({ value, tabs, onChange, trailing, class: cls }: TabsProps<T>) {
  return (
    <div class={`up-tabs ${cls ?? ''}`} role="tablist">
      {tabs.map((t) => (
        <button
          type="button"
          role="tab"
          aria-selected={t.value === value}
          class={`up-tab ${t.value === value ? 'is-on' : ''}`}
          onClick={() => onChange(t.value)}
          data-tab={t.value}
        >
          {t.label}
          {t.badge}
        </button>
      ))}
      {trailing && <div class="up-tabs-trailing">{trailing}</div>}
    </div>
  );
}
