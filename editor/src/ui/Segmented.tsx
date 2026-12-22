import { useLayoutEffect, useRef, useState } from 'preact/hooks';
import { Icon, type IconName } from './Icon';
import { tipProps } from './Tooltip';
import './segmented.css';

export interface Segment<T extends string> {
  value: T;
  label?: string;
  icon?: IconName;
  tip?: string;
  kbd?: string;
}

export interface SegmentedProps<T extends string> {
  value: T | null | 'mixed';
  options: Segment<T>[];
  onChange: (v: T) => void;
  full?: boolean;
  size?: 'md' | 'lg';
  class?: string;
  label?: string;
}

export function Segmented<T extends string>({ value, options, onChange, full, size = 'md', class: cls, label }: SegmentedProps<T>) {
  const ref = useRef<HTMLDivElement>(null);
  const [thumb, setThumb] = useState<{ x: number; w: number } | null>(null);
  const idx = options.findIndex((o) => o.value === value);
  useLayoutEffect(() => {
    const el = ref.current?.querySelectorAll<HTMLElement>('.up-seg-item')[idx];
    setThumb(el ? { x: el.offsetLeft, w: el.offsetWidth } : null);
  }, [idx, options.length]);
  return (
    <div
      ref={ref}
      class={`up-seg up-seg-${size} ${full ? 'is-full' : ''} ${cls ?? ''}`}
      role="radiogroup"
      aria-label={label}
      onKeyDown={(e) => {
        if (e.key !== 'ArrowRight' && e.key !== 'ArrowLeft') return;
        e.preventDefault();
        const n = options.length;
        const next = options[((idx < 0 ? 0 : idx) + (e.key === 'ArrowRight' ? 1 : -1) + n) % n];
        onChange(next.value);
        requestAnimationFrame(() => ref.current?.querySelector<HTMLElement>('[aria-checked="true"]')?.focus());
      }}
    >
      {thumb && <span class="up-seg-thumb" style={{ transform: `translateX(${thumb.x}px)`, width: `${thumb.w}px` }} />}
      {options.map((o) => (
        <button
          type="button"
          class={`up-seg-item ${o.value === value ? 'is-on' : ''} ${o.icon && !o.label ? 'is-icon' : ''}`}
          role="radio"
          aria-checked={o.value === value}
          aria-label={o.label ? undefined : o.tip}
          tabIndex={o.value === value || (idx < 0 && o === options[0]) ? 0 : -1}
          onClick={() => onChange(o.value)}
          {...(o.tip ? tipProps(o.tip, o.kbd) : {})}
        >
          {o.icon && <Icon name={o.icon} size={14} />}
          {o.label && <span>{o.label}</span>}
        </button>
      ))}
    </div>
  );
}
