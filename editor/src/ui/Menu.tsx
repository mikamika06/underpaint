import { signal } from '@preact/signals';
import { useEffect, useRef, useState } from 'preact/hooks';
import type { ComponentChildren } from 'preact';
import { Icon, type IconName } from './Icon';
import { Kbd } from './Kbd';
import { Popover } from './Popover';
import type { Placement, Box } from './layer';
import './menu.css';

export interface MenuAction {
  id?: string;
  label: string;
  icon?: IconName;
  swatch?: string;
  shortcut?: string;
  hint?: string;
  checked?: boolean;
  disabled?: boolean;
  danger?: boolean;
  tone?: 'component';
  run?: () => void;
  submenu?: MenuItem[];
  preview?: ComponentChildren;
}

export type MenuItem = MenuAction | { separator: true } | { heading: string };

const isAction = (i: MenuItem): i is MenuAction => 'label' in i;

export interface MenuListProps {
  items: MenuItem[];
  onDone: () => void;
  onBack?: () => void;
  active?: number;
  autofocus?: boolean;
  checkable?: boolean;
  class?: string;
}

export function MenuList({ items, onDone, onBack, autofocus = true, checkable, class: cls }: MenuListProps) {
  const ref = useRef<HTMLDivElement>(null);
  const actions = items.map((it, i) => (isAction(it) && !it.disabled ? i : -1)).filter((i) => i >= 0);
  const firstChecked = items.findIndex((it) => isAction(it) && it.checked);
  const [hi, setHi] = useState<number>(-1);
  const [sub, setSub] = useState<number>(-1);
  const subTimer = useRef(0);
  const rowRefs = useRef<(HTMLDivElement | null)[]>([]);
  const typed = useRef({ s: '', t: 0 });
  const hasChecks = checkable ?? items.some((it) => isAction(it) && it.checked !== undefined);
  const hasIcons = items.some((it) => isAction(it) && (it.icon || it.swatch));

  useEffect(() => {
    if (autofocus) ref.current?.focus({ preventScroll: true });
    if (firstChecked >= 0) {
      setHi(firstChecked);
      rowRefs.current[firstChecked]?.scrollIntoView({ block: 'nearest' });
    }
  }, []);

  useEffect(() => {
    if (hi >= 0) rowRefs.current[hi]?.scrollIntoView({ block: 'nearest' });
  }, [hi]);

  const activate = (i: number) => {
    const it = items[i];
    if (!it || !isAction(it) || it.disabled) return;
    if (it.submenu) {
      setSub(i);
      return;
    }
    onDone();
    it.run?.();
  };

  const move = (d: number) => {
    if (!actions.length) return;
    const cur = actions.indexOf(hi);
    const next = cur < 0 ? (d > 0 ? 0 : actions.length - 1) : (cur + d + actions.length) % actions.length;
    setHi(actions[next]);
  };

  const onKey = (e: KeyboardEvent) => {
    if (sub >= 0) return;
    if (e.key === 'ArrowDown') { e.preventDefault(); move(1); }
    else if (e.key === 'ArrowUp') { e.preventDefault(); move(-1); }
    else if (e.key === 'Home') { e.preventDefault(); setHi(actions[0] ?? -1); }
    else if (e.key === 'End') { e.preventDefault(); setHi(actions[actions.length - 1] ?? -1); }
    else if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); if (hi >= 0) activate(hi); }
    else if (e.key === 'ArrowRight') {
      const it = items[hi];
      if (it && isAction(it) && it.submenu) { e.preventDefault(); setSub(hi); }
    } else if (e.key === 'ArrowLeft' && onBack) { e.preventDefault(); onBack(); }
    else if (e.key.length === 1 && !e.metaKey && !e.ctrlKey) {
      const now = performance.now();
      typed.current.s = now - typed.current.t > 600 ? e.key.toLowerCase() : typed.current.s + e.key.toLowerCase();
      typed.current.t = now;
      const found = actions.find((i) => (items[i] as MenuAction).label.toLowerCase().startsWith(typed.current.s));
      if (found !== undefined) setHi(found);
    }
  };

  return (
    <div ref={ref} class={`up-menu ${cls ?? ''}`} role="menu" tabIndex={-1} onKeyDown={onKey}>
      {items.map((it, i) => {
        if ('separator' in it) return <div key={i} class="up-menu-sep" role="separator" />;
        if ('heading' in it) return <div key={i} class="up-menu-heading">{it.heading}</div>;
        return (
          <div
            key={i}
            ref={(el) => {
              rowRefs.current[i] = el;
            }}
            class={`up-menu-item ${hi === i ? 'is-hi' : ''} ${it.disabled ? 'is-disabled' : ''} ${it.danger ? 'is-danger' : ''} ${it.tone === 'component' ? 'is-component' : ''} ${sub === i ? 'is-open' : ''}`}
            role={it.checked !== undefined ? 'menuitemcheckbox' : 'menuitem'}
            aria-checked={it.checked}
            aria-disabled={it.disabled}
            data-label={it.label}
            onPointerEnter={() => {
              if (it.disabled) return;
              setHi(i);
              clearTimeout(subTimer.current);
              subTimer.current = window.setTimeout(() => setSub(it.submenu ? i : -1), 120);
            }}
            onPointerLeave={() => clearTimeout(subTimer.current)}
            onClick={() => activate(i)}
          >
            {hasChecks && <span class="up-menu-check">{it.checked && <Icon name="check" size={14} />}</span>}
            {it.swatch && <span class="up-menu-swatch up-checker"><i style={{ background: it.swatch }} /></span>}
            {it.icon ? <Icon name={it.icon} size={16} class="up-menu-icon" /> : hasIcons && !it.swatch ? <span class="up-menu-icon-gap" /> : null}
            <span class="up-menu-label">{it.preview ?? it.label}</span>
            {it.hint && <span class="up-menu-hint">{it.hint}</span>}
            {it.shortcut && <Kbd keys={it.shortcut} />}
            {it.submenu && <Icon name="chevron-right" size={14} class="up-menu-sub" />}
            {it.submenu && sub === i && (
              <SubMenu anchor={rowRefs.current[i]} items={it.submenu} onDone={onDone} onBack={() => { setSub(-1); ref.current?.focus(); }} />
            )}
          </div>
        );
      })}
    </div>
  );
}

function SubMenu({ anchor, items, onDone, onBack }: { anchor: Element | null; items: MenuItem[]; onDone: () => void; onBack: () => void }) {
  return (
    <Popover open anchor={anchor} onClose={onBack} placement="right-start" offset={2} class="up-menu-pop" focus={false} role="menu">
      <MenuList items={items} onDone={onDone} onBack={onBack} />
    </Popover>
  );
}

export interface MenuProps {
  open: boolean;
  anchor: Element | Box | null;
  items: MenuItem[];
  onClose: () => void;
  placement?: Placement;
  width?: number;
  minWidth?: number;
}

export function Menu({ open, anchor, items, onClose, placement = 'bottom-start', width, minWidth }: MenuProps) {
  return (
    <Popover open={open} anchor={anchor} onClose={onClose} placement={placement} width={width} class="up-menu-pop" focus={false} role="menu">
      <div style={minWidth ? { minWidth: `${minWidth}px` } : undefined}>
        <MenuList items={items} onDone={onClose} />
      </div>
    </Popover>
  );
}

const ctx = signal<{ x: number; y: number; items: MenuItem[] } | null>(null);

export function openContextMenu(e: { clientX: number; clientY: number; preventDefault?: () => void }, items: MenuItem[]): void {
  e.preventDefault?.();
  ctx.value = { x: e.clientX, y: e.clientY, items };
}

export function closeContextMenu(): void {
  ctx.value = null;
}

export function ContextMenuHost() {
  const c = ctx.value;
  if (!c) return null;
  return (
    <Menu
      open
      anchor={{ x: c.x, y: c.y, w: 0, h: 0 }}
      items={c.items}
      onClose={closeContextMenu}
      placement="right-start"
      minWidth={200}
    />
  );
}
