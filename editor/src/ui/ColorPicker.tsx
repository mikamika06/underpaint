import { useEffect, useRef, useState } from 'preact/hooks';
import { Icon } from './Icon';
import { Button } from './Button';
import { NumberField, type Phase } from './NumberField';
import { parseColor, rgbToHsv, hsvToHex, toHex, hsvToRgb, normalizeHex, type HSVA } from './color';
import { tipProps } from './Tooltip';
import './color.css';

function useDrag(onPos: (x: number, y: number, phase: Phase) => void, inset = 0) {
  const ref = useRef<HTMLDivElement>(null);
  const active = useRef(false);
  const read = (e: PointerEvent, phase: Phase) => {
    const el = ref.current;
    if (!el) return;
    const r = el.getBoundingClientRect();
    const x = Math.max(0, Math.min(1, (e.clientX - r.left - inset) / Math.max(1, r.width - inset * 2)));
    const y = Math.max(0, Math.min(1, (e.clientY - r.top) / r.height));
    onPos(x, y, phase);
  };
  return {
    ref,
    onPointerDown: (e: PointerEvent) => {
      if (e.button !== 0) return;
      e.preventDefault();
      (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
      active.current = true;
      read(e, 'live');
    },
    onPointerMove: (e: PointerEvent) => active.current && read(e, 'live'),
    onPointerUp: (e: PointerEvent) => {
      if (!active.current) return;
      active.current = false;
      read(e, 'commit');
    },
    onPointerCancel: () => (active.current = false),
  };
}

export function SVSquare({ hsv, onChange }: { hsv: HSVA; onChange: (c: HSVA, phase: Phase) => void }) {
  const d = useDrag((x, y, phase) => onChange({ ...hsv, s: x, v: 1 - y }, phase));
  const hue = hsvToHex({ h: hsv.h, s: 1, v: 1, a: 1 });
  const step = (dx: number, dy: number) => onChange({ ...hsv, s: Math.max(0, Math.min(1, hsv.s + dx)), v: Math.max(0, Math.min(1, hsv.v + dy)) }, 'commit');
  return (
    <div
      {...d}
      class="up-sv"
      tabIndex={0}
      role="slider"
      aria-label="Saturation and brightness"
      aria-valuetext={`saturation ${Math.round(hsv.s * 100)}%, brightness ${Math.round(hsv.v * 100)}%`}
      style={{ background: `linear-gradient(to top, #000, transparent), linear-gradient(to right, #fff, ${hue})` }}
      onKeyDown={(e) => {
        const k = e.shiftKey ? 0.1 : 0.01;
        if (e.key === 'ArrowLeft') step(-k, 0);
        else if (e.key === 'ArrowRight') step(k, 0);
        else if (e.key === 'ArrowUp') step(0, k);
        else if (e.key === 'ArrowDown') step(0, -k);
        else return;
        e.preventDefault();
      }}
    >
      <span
        class="up-sv-thumb"
        style={{ left: `${hsv.s * 100}%`, top: `${(1 - hsv.v) * 100}%`, background: hsvToHex({ ...hsv, a: 1 }) }}
      />
    </div>
  );
}

export function HueSlider({ hsv, onChange }: { hsv: HSVA; onChange: (c: HSVA, phase: Phase) => void }) {
  const d = useDrag((x, _y, phase) => onChange({ ...hsv, h: Math.min(359.99, x * 360) }, phase), 7);
  return (
    <div
      {...d}
      class="up-slider up-slider-hue"
      tabIndex={0}
      role="slider"
      aria-label="Hue"
      aria-valuenow={Math.round(hsv.h)}
      aria-valuemin={0}
      aria-valuemax={360}
      onKeyDown={(e) => {
        const k = e.shiftKey ? 10 : 1;
        if (e.key === 'ArrowLeft' || e.key === 'ArrowDown') onChange({ ...hsv, h: Math.max(0, hsv.h - k) }, 'commit');
        else if (e.key === 'ArrowRight' || e.key === 'ArrowUp') onChange({ ...hsv, h: Math.min(359.99, hsv.h + k) }, 'commit');
        else return;
        e.preventDefault();
      }}
    >
      <span class="up-slider-thumb" style={{ left: `calc(7px + (100% - 14px) * ${hsv.h / 360})`, background: hsvToHex({ h: hsv.h, s: 1, v: 1, a: 1 }) }} />
    </div>
  );
}

export function AlphaSlider({ hsv, onChange }: { hsv: HSVA; onChange: (c: HSVA, phase: Phase) => void }) {
  const d = useDrag((x, _y, phase) => onChange({ ...hsv, a: Math.round(x * 100) / 100 }, phase), 7);
  const solid = hsvToRgb({ ...hsv, a: 1 });
  const c = `${Math.round(solid.r)}, ${Math.round(solid.g)}, ${Math.round(solid.b)}`;
  return (
    <div
      {...d}
      class="up-slider up-slider-alpha up-checker"
      tabIndex={0}
      role="slider"
      aria-label="Opacity"
      aria-valuenow={Math.round(hsv.a * 100)}
      aria-valuemin={0}
      aria-valuemax={100}
      onKeyDown={(e) => {
        const k = e.shiftKey ? 0.1 : 0.01;
        if (e.key === 'ArrowLeft' || e.key === 'ArrowDown') onChange({ ...hsv, a: Math.max(0, +(hsv.a - k).toFixed(2)) }, 'commit');
        else if (e.key === 'ArrowRight' || e.key === 'ArrowUp') onChange({ ...hsv, a: Math.min(1, +(hsv.a + k).toFixed(2)) }, 'commit');
        else return;
        e.preventDefault();
      }}
    >
      <span class="up-slider-fill" style={{ background: `linear-gradient(to right, rgba(${c}, 0), rgb(${c}))` }} />
      <span class="up-slider-thumb" style={{ left: `calc(7px + (100% - 14px) * ${hsv.a})` }}>
        <i style={{ background: `rgba(${c}, ${hsv.a})` }} />
      </span>
    </div>
  );
}

interface EyeDropperCtor {
  new (): { open: () => Promise<{ sRGBHex: string }> };
}

export const hasEyeDropper = typeof window !== 'undefined' && 'EyeDropper' in window;

export async function pickScreenColor(): Promise<string | null> {
  const E = (window as unknown as { EyeDropper?: EyeDropperCtor }).EyeDropper;
  if (!E) return null;
  try {
    const r = await new E().open();
    return normalizeHex(r.sRGBHex);
  } catch {
    return null;
  }
}

export function HexField({ hex, onChange }: { hex: string; onChange: (hex: string) => void }) {
  const shown = hex.slice(1, 7);
  const [text, setText] = useState(shown);
  const [editing, setEditing] = useState(false);
  useEffect(() => {
    if (!editing) setText(shown);
  }, [shown, editing]);
  const commit = () => {
    const t = text.trim().replace(/^#/, '');
    const n = normalizeHex(t);
    if (!n) {
      setText(shown);
      return;
    }
    const c = parseColor(n)!;
    const keepAlpha = t.length === 3 || t.length === 6;
    const old = parseColor(hex)!;
    const out = toHex({ ...c, a: keepAlpha ? old.a : c.a });
    if (out !== hex) onChange(out);
    setText(out.slice(1, 7));
  };
  return (
    <div class={`up-field up-hex ${editing ? 'is-editing' : ''}`}>
      <span class="up-field-handle is-static"><span class="up-field-label">#</span></span>
      <input
        class="up-field-input up-num"
        value={text}
        maxLength={9}
        spellcheck={false}
        aria-label="Hex colour"
        onFocus={(e) => {
          setEditing(true);
          (e.target as HTMLInputElement).select();
        }}
        onBlur={() => {
          commit();
          setEditing(false);
        }}
        onInput={(e) => setText((e.target as HTMLInputElement).value.toUpperCase())}
        onKeyDown={(e) => {
          if (e.key === 'Enter') {
            commit();
            (e.target as HTMLInputElement).select();
          } else if (e.key === 'Escape') {
            e.stopPropagation();
            setText(shown);
            (e.target as HTMLInputElement).blur();
          }
        }}
      />
    </div>
  );
}

export interface ColorPickerProps {
  value: string;
  onChange: (hex: string, phase: Phase) => void;
  compact?: boolean;
}

export function ColorPicker({ value, onChange }: ColorPickerProps) {
  const [hsv, setHsv] = useState<HSVA>(() => rgbToHsv(parseColor(value) ?? { r: 0, g: 0, b: 0, a: 1 }));
  const lastOut = useRef<string>(toHex(parseColor(value) ?? { r: 0, g: 0, b: 0, a: 1 }));
  useEffect(() => {
    const c = parseColor(value);
    if (!c) return;
    const hex = toHex(c);
    if (hex === lastOut.current) return;
    lastOut.current = hex;
    const next = rgbToHsv(c);
    setHsv((prev) => (next.s === 0 || next.v === 0 ? { ...next, h: prev.h, s: next.v === 0 ? prev.s : next.s } : next));
  }, [value]);
  const set = (c: HSVA, phase: Phase) => {
    setHsv(c);
    const hex = toHex(hsvToRgb(c));
    if (hex !== lastOut.current || phase === 'commit') {
      lastOut.current = hex;
      onChange(hex, phase);
    }
  };
  const hex = toHex(hsvToRgb(hsv));
  return (
    <div class="up-cp">
      <SVSquare hsv={hsv} onChange={set} />
      <div class="up-cp-sliders">
        {hasEyeDropper && (
          <Button
            icon="pipette"
            tip="Pick colour from screen"
            kbd="i"
            onClick={async () => {
              const h = await pickScreenColor();
              if (h) set(rgbToHsv(parseColor(h)!), 'commit');
            }}
          />
        )}
        <div class="up-cp-tracks">
          <HueSlider hsv={hsv} onChange={set} />
          <AlphaSlider hsv={hsv} onChange={set} />
        </div>
      </div>
      <div class="up-cp-fields">
        <HexField hex={hex} onChange={(h) => set(rgbToHsv(parseColor(h)!), 'commit')} />
        <NumberField
          value={Math.round(hsv.a * 100)}
          suffix="%"
          min={0}
          max={100}
          precision={0}
          width={64}
          tip="Opacity"
          icon="blend"
          onChange={(v, phase) => set({ ...hsv, a: v / 100 }, phase)}
        />
      </div>
    </div>
  );
}

export function Swatch({ color, size = 16, selected, onClick, tip, ring }: { color: string; size?: number; selected?: boolean; onClick?: (e: MouseEvent) => void; tip?: string; ring?: boolean }) {
  const Tag = onClick ? 'button' : 'span';
  return (
    <Tag
      type={onClick ? 'button' : undefined}
      class={`up-swatch up-checker ${selected ? 'is-selected' : ''} ${ring ? 'has-ring' : ''}`}
      style={{ width: `${size}px`, height: `${size}px` }}
      onClick={onClick}
      {...(tip ? tipProps(tip) : {})}
    >
      <i style={{ background: color }} />
    </Tag>
  );
}

export { Icon };
