import { signal } from '@preact/signals';
import type { ComponentChildren } from 'preact';
import { NumberField, Menu, type IconName, type MenuItem, type Phase } from '../../ui';
import { commonProp, setProps, num, fmt, numberTokens, resolveValue, type Target } from '../model';

const menuState = signal<{ anchor: Element; items: MenuItem[]; placement?: 'bottom-start' | 'bottom-end' | 'left-start' } | null>(null);

export function openMenu(anchor: Element, items: MenuItem[], placement?: 'bottom-start' | 'bottom-end' | 'left-start'): void {
  menuState.value = { anchor, items, placement };
}

export function DesignMenuHost() {
  const m = menuState.value;
  if (!m) return null;
  return <Menu open anchor={m.anchor} items={m.items} placement={m.placement ?? 'bottom-start'} onClose={() => (menuState.value = null)} minWidth={180} />;
}

export function tokenItemsFor(list: Target[], key: string, filter?: (name: string) => boolean): MenuItem[] {
  const toks = numberTokens.value.filter((t) => !filter || filter(t.name));
  if (!toks.length) return [{ label: 'No number tokens in this document', disabled: true }];
  const cur = commonProp(list, key);
  return [
    { heading: 'Tokens' },
    ...toks.map((t) => ({ label: t.name, hint: t.value, checked: cur === `$${t.name}`, run: () => setProps(list, { [key]: `$${t.name}` }) })),
  ];
}

export interface PropNumberProps {
  list: Target[];
  k: string;
  label?: string;
  icon?: IconName;
  tip?: string;
  fallback?: (t: Target) => number | null;
  min?: number;
  max?: number;
  step?: number;
  precision?: number;
  suffix?: string;
  scale?: number;
  width?: number | string;
  disabled?: boolean;
  tokens?: boolean | ((name: string) => boolean);
  write?: (v: number) => Record<string, string | null>;
  trailing?: ComponentChildren;
  placeholder?: string;
  name?: string;
}

export function PropNumber(p: PropNumberProps) {
  const raw = commonProp(p.list, p.k);
  const token = typeof raw === 'string' && raw.startsWith('$') ? raw.slice(1) : null;
  let value: number | null | 'mixed' = null;
  if (raw === 'mixed') value = 'mixed';
  else if (raw != null && !token) value = num(raw);
  if (value == null && raw !== 'mixed' && !token && p.fallback) {
    const vals = p.list.map((t) => p.fallback!(t));
    value = vals.every((v) => v === vals[0]) ? vals[0] : 'mixed';
  }
  const tokenFilter = typeof p.tokens === 'function' ? p.tokens : undefined;
  const onChange = (v: number, phase: Phase) => setProps(p.list, p.write ? p.write(v) : { [p.k]: fmt(v) }, phase, p.k);
  return (
    <NumberField
      name={p.name ?? p.k}
      value={value}
      label={p.label}
      icon={p.icon}
      tip={p.tip}
      min={p.min}
      max={p.max}
      step={p.step}
      precision={p.precision}
      suffix={p.suffix}
      scale={p.scale}
      width={p.width}
      disabled={p.disabled}
      placeholder={p.placeholder}
      trailing={p.trailing}
      token={token}
      onDetach={token ? () => setProps(p.list, { [p.k]: fmt(num(resolveValue(`$${token}`)) ?? 0) }) : undefined}
      tokenMenu={p.tokens ? (a) => openMenu(a, tokenItemsFor(p.list, p.k, tokenFilter)) : undefined}
      onRawText={
        p.tokens
          ? (text) => {
              const name = text.slice(1);
              if (!numberTokens.value.some((t) => t.name === name)) return false;
              setProps(p.list, { [p.k]: `$${name}` });
              return true;
            }
          : undefined
      }
      onChange={onChange}
    />
  );
}
