import type { ComponentChildren } from 'preact';
import { useEffect, useRef, useState } from 'preact/hooks';
import { Icon, type IconName } from './Icon';
import { evalExpr, formatNum, roundTo } from './expr';
import { tipProps } from './Tooltip';
import './field.css';

export type Phase = 'live' | 'commit';

export interface NumberFieldProps {
  value: number | null | 'mixed';
  onChange: (v: number, phase: Phase) => void;
  label?: string;
  icon?: IconName;
  suffix?: string;
  min?: number;
  max?: number;
  step?: number;
  precision?: number;
  scale?: number;
  placeholder?: string;
  tip?: string;
  disabled?: boolean;
  width?: number | string;
  token?: string | null;
  onDetach?: () => void;
  onTokenClick?: (anchor: Element) => void;
  trailing?: ComponentChildren;
  class?: string;
  name?: string;
  scrubPx?: number;
  onRawText?: (text: string) => boolean;
  tokenMenu?: (anchor: Element) => void;
}

export function NumberField(p: NumberFieldProps) {
  const scale = p.scale ?? 1;
  const precision = p.precision ?? 2;
  const step = p.step ?? 1;
  const mixed = p.value === 'mixed';
  const real = typeof p.value === 'number' ? p.value : null;
  const shown = real == null ? '' : formatNum(real * scale, precision);
  const [text, setText] = useState(shown);
  const [editing, setEditing] = useState(false);
  const [scrubbing, setScrubbing] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const scrub = useRef<{ start: number; acc: number; last: number; locked: boolean; x: number } | null>(null);

  useEffect(() => {
    if (!editing) setText(shown);
  }, [shown, editing]);

  const clamp = (v: number) => {
    if (p.min != null) v = Math.max(p.min, v);
    if (p.max != null) v = Math.min(p.max, v);
    return v;
  };

  const emit = (display: number, phase: Phase) => {
    const v = clamp(roundTo(display / scale, precision + (scale !== 1 ? 2 : 0)));
    p.onChange(v, phase);
  };

  const commitText = () => {
    const cur = real == null ? null : real * scale;
    const raw = p.suffix && text.endsWith(p.suffix) ? text.slice(0, -p.suffix.length) : text;
    if (p.onRawText && raw.trim().startsWith('$') && p.onRawText(raw.trim())) {
      setText(shown);
      return;
    }
    const v = evalExpr(raw, cur);
    if (v == null) {
      setText(shown);
      return;
    }
    if (cur == null || roundTo(v, precision) !== roundTo(cur, precision)) emit(v, 'commit');
    setText(formatNum(clamp(v / scale) * scale, precision));
  };

  const onKey = (e: KeyboardEvent) => {
    if (e.key === 'Enter') {
      e.preventDefault();
      commitText();
      input.current?.select();
    } else if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      setText(shown);
      setEditing(false);
      input.current?.blur();
    } else if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
      e.preventDefault();
      const base = evalExpr(text, real == null ? null : real * scale) ?? (real ?? 0) * scale;
      const d = (e.key === 'ArrowUp' ? 1 : -1) * step * (e.shiftKey ? 10 : 1);
      const next = clamp((base + d) / scale) * scale;
      setText(formatNum(next, precision));
      emit(next, 'commit');
      requestAnimationFrame(() => input.current?.select());
    }
  };

  const onScrubDown = (e: PointerEvent) => {
    if (p.disabled || e.button !== 0) return;
    e.preventDefault();
    const el = e.currentTarget as HTMLElement;
    el.setPointerCapture(e.pointerId);
    const start = (real ?? 0) * scale;
    scrub.current = { start, acc: 0, last: start, locked: false, x: e.clientX };
    input.current?.blur();
  };

  const onScrubMove = (e: PointerEvent) => {
    const s = scrub.current;
    if (!s) return;
    const dx = document.pointerLockElement ? e.movementX : e.clientX - s.x;
    s.x = e.clientX;
    if (!s.locked && Math.abs(s.acc + dx) > 2) {
      s.locked = true;
      setScrubbing(true);
      const el = e.currentTarget as HTMLElement;
      try {
        const r = el.requestPointerLock?.() as unknown;
        if (r && typeof (r as Promise<void>).catch === 'function') (r as Promise<void>).catch(() => {});
      } catch {}
    }
    s.acc += dx;
    if (!s.locked) return;
    const mult = (e.shiftKey ? 10 : 1) * (e.altKey ? 0.1 : 1);
    const per = p.scrubPx ?? 2;
    const raw = s.start + Math.trunc(s.acc / per) * step * mult;
    const q = e.altKey ? roundTo(raw, Math.max(1, precision)) : roundTo(raw, precision);
    const next = clamp(q / scale) * scale;
    if (next !== s.last) {
      s.last = next;
      setText(formatNum(next, precision));
      emit(next, 'live');
    }
  };

  const onScrubUp = (e: PointerEvent) => {
    const s = scrub.current;
    scrub.current = null;
    if (document.pointerLockElement) document.exitPointerLock?.();
    setScrubbing(false);
    if (!s) return;
    if (s.locked && s.last !== s.start) emit(s.last, 'commit');
    else if (!s.locked) {
      input.current?.focus();
      input.current?.select();
    }
    (e.currentTarget as HTMLElement).releasePointerCapture?.(e.pointerId);
  };

  const style = p.width != null ? { width: typeof p.width === 'number' ? `${p.width}px` : p.width } : undefined;
  const handle = p.icon || p.label;

  if (p.token) {
    return (
      <div class={`up-field up-field-token ${p.class ?? ''}`} style={style} {...(p.tip ? tipProps(p.tip) : {})}>
        {handle && (
          <span class="up-field-handle">{p.icon ? <Icon name={p.icon} size={14} /> : <span class="up-field-label">{p.label}</span>}</span>
        )}
        <button type="button" class="up-token-chip" onClick={(e) => (p.onTokenClick ?? p.tokenMenu)?.(e.currentTarget as Element)}>
          <span class="up-token-glyph">$</span>
          <span class="up-token-name">{p.token}</span>
        </button>
        {p.onDetach && (
          <button type="button" class="up-field-detach" {...tipProps('Detach token')} onClick={p.onDetach}>
            <Icon name="unlink" size={12} />
          </button>
        )}
      </div>
    );
  }

  return (
    <div
      class={`up-field ${editing ? 'is-editing' : ''} ${scrubbing ? 'is-scrubbing' : ''} ${p.disabled ? 'is-disabled' : ''} ${p.class ?? ''}`}
      style={style}
      {...(p.tip ? tipProps(p.tip) : {})}
    >
      {handle && (
        <span
          class="up-field-handle"
          onPointerDown={onScrubDown}
          onPointerMove={onScrubMove}
          onPointerUp={onScrubUp}
          onPointerCancel={onScrubUp}
        >
          {p.icon ? <Icon name={p.icon} size={14} /> : <span class="up-field-label">{p.label}</span>}
        </span>
      )}
      <input
        ref={input}
        name={p.name}
        class="up-field-input up-num"
        value={!editing && p.suffix && text !== '' ? `${text}${p.suffix}` : text}
        placeholder={mixed ? 'Mixed' : p.placeholder}
        disabled={p.disabled}
        spellcheck={false}
        autocomplete="off"
        inputMode="decimal"
        onFocus={(e) => {
          setEditing(true);
          (e.target as HTMLInputElement).select();
        }}
        onBlur={() => {
          commitText();
          setEditing(false);
        }}
        onInput={(e) => setText((e.target as HTMLInputElement).value)}
        onKeyDown={onKey}
      />
      {p.trailing}
    </div>
  );
}

export interface TextFieldProps {
  value: string;
  onChange: (v: string) => void;
  placeholder?: string;
  icon?: IconName;
  label?: string;
  mono?: boolean;
  width?: number | string;
  live?: boolean;
  class?: string;
  autofocus?: boolean;
  mixed?: boolean;
  name?: string;
  selectOnFocus?: boolean;
  onEnter?: () => void;
}

export function TextField(p: TextFieldProps) {
  const [text, setText] = useState(p.value);
  const [editing, setEditing] = useState(false);
  const ref = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (!editing) setText(p.value);
  }, [p.value, editing]);
  useEffect(() => {
    if (p.autofocus) {
      ref.current?.focus();
      ref.current?.select();
    }
  }, []);
  const commit = () => {
    if (text !== p.value) p.onChange(text);
  };
  return (
    <div class={`up-field ${editing ? 'is-editing' : ''} ${p.class ?? ''}`} style={p.width != null ? { width: typeof p.width === 'number' ? `${p.width}px` : p.width } : undefined}>
      {(p.icon || p.label) && (
        <span class="up-field-handle is-static">{p.icon ? <Icon name={p.icon} size={14} /> : <span class="up-field-label">{p.label}</span>}</span>
      )}
      <input
        ref={ref}
        name={p.name}
        class={`up-field-input ${p.mono ? 'up-field-mono' : ''}`}
        value={text}
        placeholder={p.mixed ? 'Mixed' : p.placeholder}
        spellcheck={false}
        autocomplete="off"
        onFocus={(e) => {
          setEditing(true);
          if (p.selectOnFocus !== false) (e.target as HTMLInputElement).select();
        }}
        onBlur={() => {
          commit();
          setEditing(false);
        }}
        onInput={(e) => {
          const v = (e.target as HTMLInputElement).value;
          setText(v);
          if (p.live) p.onChange(v);
        }}
        onKeyDown={(e) => {
          if (e.key === 'Enter') {
            e.preventDefault();
            commit();
            p.onEnter?.();
            (e.target as HTMLInputElement).select();
          } else if (e.key === 'Escape') {
            e.stopPropagation();
            setText(p.value);
            setEditing(false);
            (e.target as HTMLInputElement).blur();
          }
        }}
      />
    </div>
  );
}
