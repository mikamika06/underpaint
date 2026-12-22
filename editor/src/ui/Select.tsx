import type { ComponentChildren } from 'preact';
import { useMemo, useRef, useState, useEffect } from 'preact/hooks';
import { Icon, type IconName } from './Icon';
import { Popover } from './Popover';
import { fuzzy, Highlight } from './fuzzy';
import { tipProps } from './Tooltip';
import './select.css';

export interface Option<T = string> {
  value: T;
  label: string;
  icon?: IconName;
  hint?: string;
  group?: string;
  swatch?: string;
  preview?: (label: ComponentChildren) => ComponentChildren;
  disabled?: boolean;
}

export interface SelectProps<T = string> {
  value: T | null | 'mixed';
  options: Option<T>[];
  onChange: (v: T) => void;
  placeholder?: string;
  icon?: IconName;
  width?: number | string;
  menuWidth?: number;
  searchable?: boolean;
  tip?: string;
  disabled?: boolean;
  class?: string;
  variant?: 'field' | 'ghost';
  renderValue?: (o: Option<T> | null) => ComponentChildren;
}

export function Select<T = string>(p: SelectProps<T>) {
  const ref = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);
  const cur = p.value === 'mixed' ? null : p.options.find((o) => o.value === p.value) ?? null;
  const label = p.value === 'mixed' ? 'Mixed' : cur?.label ?? p.placeholder ?? '';
  const style = p.width != null ? { width: typeof p.width === 'number' ? `${p.width}px` : p.width } : undefined;
  return (
    <>
      <button
        ref={ref}
        type="button"
        class={`up-select up-select-${p.variant ?? 'field'} ${open ? 'is-open' : ''} ${p.value === 'mixed' || !cur ? 'is-empty' : ''} ${p.class ?? ''}`}
        style={style}
        disabled={p.disabled}
        aria-haspopup="listbox"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        onKeyDown={(e) => {
          if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
            e.preventDefault();
            setOpen(true);
          }
        }}
        {...(p.tip ? tipProps(p.tip) : {})}
      >
        {p.icon && <Icon name={p.icon} size={14} class="up-select-lead" />}
        {cur?.swatch && <span class="up-select-swatch up-checker"><i style={{ background: cur.swatch }} /></span>}
        <span class="up-select-value">{p.renderValue ? p.renderValue(cur) : label}</span>
        <Icon name="chevron-down" size={12} class="up-select-chev" />
      </button>
      <Popover open={open} anchor={ref.current} onClose={() => setOpen(false)} placement="bottom-start" class="up-select-pop" focus={false} role="listbox">
        <OptionList
          options={p.options}
          value={p.value === 'mixed' ? null : p.value}
          searchable={p.searchable ?? p.options.length > 8}
          minWidth={Math.max(p.menuWidth ?? 0, ref.current?.offsetWidth ?? 0)}
          onPick={(v) => {
            setOpen(false);
            p.onChange(v);
            ref.current?.focus();
          }}
        />
      </Popover>
    </>
  );
}

export interface OptionListProps<T> {
  options: Option<T>[];
  value: T | null;
  searchable: boolean;
  onPick: (v: T) => void;
  minWidth?: number;
  placeholder?: string;
  query?: string;
  onQuery?: (q: string) => void;
}

export function OptionList<T>({ options, value, searchable, onPick, minWidth, placeholder = 'Search', query, onQuery }: OptionListProps<T>) {
  const [q0, setQ0] = useState('');
  const q = query ?? q0;
  const setQ = onQuery ?? setQ0;
  const listRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const shown = useMemo(() => {
    if (!q.trim()) return options.map((o) => ({ o, marks: [] as number[], score: 0 }));
    return options
      .map((o) => {
        const h = fuzzy(q, o.label);
        return h ? { o, marks: h.marks, score: h.score } : null;
      })
      .filter((x): x is { o: Option<T>; marks: number[]; score: number } => !!x)
      .sort((a, b) => b.score - a.score);
  }, [options, q]);
  const startIdx = Math.max(0, shown.findIndex((s) => s.o.value === value));
  const [hi, setHi] = useState(startIdx);
  useEffect(() => setHi(q ? 0 : startIdx), [q]);
  useEffect(() => {
    (searchable ? inputRef.current : listRef.current)?.focus({ preventScroll: true });
  }, []);
  useEffect(() => {
    listRef.current?.querySelector(`[data-i="${hi}"]`)?.scrollIntoView({ block: 'nearest' });
  }, [hi, shown]);
  const onKey = (e: KeyboardEvent) => {
    if (e.key === 'ArrowDown') { e.preventDefault(); setHi(Math.min(shown.length - 1, hi + 1)); }
    else if (e.key === 'ArrowUp') { e.preventDefault(); setHi(Math.max(0, hi - 1)); }
    else if (e.key === 'Enter') {
      e.preventDefault();
      const s = shown[hi];
      if (s && !s.o.disabled) onPick(s.o.value);
    }
  };
  let lastGroup: string | undefined;
  return (
    <div class="up-options" style={minWidth ? { minWidth: `${minWidth}px` } : undefined} onKeyDown={onKey}>
      {searchable && (
        <div class="up-options-search">
          <Icon name="search" size={14} />
          <input ref={inputRef} value={q} placeholder={placeholder} onInput={(e) => setQ((e.target as HTMLInputElement).value)} spellcheck={false} />
        </div>
      )}
      <div ref={listRef} class="up-options-list" tabIndex={-1}>
        {shown.length === 0 && <div class="up-options-empty">No matches</div>}
        {shown.map((s, i) => {
          const head = !q && s.o.group && s.o.group !== lastGroup ? s.o.group : null;
          lastGroup = s.o.group;
          const text = <Highlight text={s.o.label} marks={s.marks} />;
          return (
            <>
              {head && <div class="up-menu-heading">{head}</div>}
              <div
                data-i={i}
                role="option"
                aria-selected={s.o.value === value}
                class={`up-option ${i === hi ? 'is-hi' : ''} ${s.o.value === value ? 'is-selected' : ''} ${s.o.disabled ? 'is-disabled' : ''}`}
                onPointerMove={() => i !== hi && setHi(i)}
                onClick={() => !s.o.disabled && onPick(s.o.value)}
              >
                <span class="up-option-check">{s.o.value === value && <Icon name="check" size={14} />}</span>
                {s.o.swatch && <span class="up-select-swatch up-checker"><i style={{ background: s.o.swatch }} /></span>}
                {s.o.icon && <Icon name={s.o.icon} size={16} class="up-option-icon" />}
                <span class="up-option-label">{s.o.preview ? s.o.preview(text) : text}</span>
                {s.o.hint && <span class="up-option-hint">{s.o.hint}</span>}
              </div>
            </>
          );
        })}
      </div>
    </div>
  );
}

export interface ComboboxProps {
  value: string;
  options: Option<string>[];
  onChange: (v: string) => void;
  placeholder?: string;
  icon?: IconName;
  width?: number | string;
}

export function Combobox(p: ComboboxProps) {
  const wrap = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  const [q, setQ] = useState('');
  const commit = (v: string) => {
    setOpen(false);
    setQ('');
    if (v !== p.value) p.onChange(v);
  };
  return (
    <div ref={wrap} class={`up-combo ${open ? 'is-open' : ''}`} style={p.width != null ? { width: typeof p.width === 'number' ? `${p.width}px` : p.width } : undefined}>
      {p.icon && <Icon name={p.icon} size={14} class="up-select-lead" />}
      <input
        value={open ? q : p.value}
        placeholder={open ? p.value || p.placeholder : p.placeholder}
        spellcheck={false}
        onFocus={() => {
          setOpen(true);
          setQ('');
        }}
        onInput={(e) => setQ((e.target as HTMLInputElement).value)}
        onKeyDown={(e) => {
          if (e.key === 'Enter' && !q) {
            e.preventDefault();
            setOpen(false);
            (e.target as HTMLInputElement).blur();
          } else if (e.key === 'Tab') setOpen(false);
        }}
      />
      <Icon name="chevron-down" size={12} class="up-select-chev" />
      <Popover open={open} anchor={wrap.current} onClose={() => { setOpen(false); setQ(''); }} placement="bottom-start" class="up-select-pop" focus={false} role="listbox">
        <OptionList options={p.options} value={p.value} searchable={false} query={q} onQuery={setQ} minWidth={wrap.current?.offsetWidth} onPick={commit} />
      </Popover>
    </div>
  );
}
