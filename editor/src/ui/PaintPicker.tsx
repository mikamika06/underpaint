import { useMemo, useRef, useState } from 'preact/hooks';
import { Icon } from './Icon';
import { Button } from './Button';
import { Segmented } from './Segmented';
import { NumberField, TextField, type Phase } from './NumberField';
import { Select } from './Select';
import { ColorPicker, Swatch } from './ColorPicker';
import { parseColor, toHex } from './color';
import { fuzzy, Highlight } from './fuzzy';
import { tipProps } from './Tooltip';
import { paintCss, stopsCss, interpolateAt, type UiPaint, type Stop, type TokenColor, type Resolve } from './paint';
import './paint.css';

export interface PaintPickerProps {
  paint: UiPaint;
  onChange: (p: UiPaint, phase: Phase) => void;
  tokens?: TokenColor[];
  docColors?: string[];
  images?: { src: string; label: string }[];
  resolve?: Resolve;
  onClose?: () => void;
  title?: string;
  allowTypes?: UiPaint['type'][];
}

const TYPES: { value: UiPaint['type']; icon: 'square' | 'arrow-down' | 'circle-dot' | 'image'; tip: string }[] = [
  { value: 'solid', icon: 'square', tip: 'Solid' },
  { value: 'linear', icon: 'arrow-down', tip: 'Linear gradient' },
  { value: 'radial', icon: 'circle-dot', tip: 'Radial gradient' },
  { value: 'image', icon: 'image', tip: 'Image' },
];

const idResolve: Resolve = (c) => c;

export function firstColor(p: UiPaint): string {
  if (p.type === 'solid') return p.color;
  if (p.type === 'image') return '#000000';
  return p.stops[0]?.color ?? '#000000';
}

export function convertPaint(p: UiPaint, to: UiPaint['type'], resolve: Resolve): UiPaint {
  if (p.type === to) return p;
  const base = firstColor(p);
  const hex = toHex(parseColor(resolve(base)) ?? { r: 0, g: 0, b: 0, a: 1 });
  const stops: Stop[] = p.type === 'linear' || p.type === 'radial' ? p.stops : [
    { pos: 0, color: hex },
    { pos: 1, color: toHex({ ...(parseColor(hex) ?? { r: 0, g: 0, b: 0, a: 1 }), a: 0 }) },
  ];
  if (to === 'solid') return { type: 'solid', color: base };
  if (to === 'linear') return { type: 'linear', angle: 180, stops };
  if (to === 'radial') return { type: 'radial', cx: 0.5, cy: 0.5, stops };
  return { type: 'image', src: '', fit: 'cover' };
}

export function PaintPicker({ paint, onChange, tokens = [], docColors = [], images = [], resolve = idResolve, onClose, title, allowTypes }: PaintPickerProps) {
  const [tab, setTab] = useState<'custom' | 'tokens'>(paint.type === 'solid' && paint.color.startsWith('$') ? 'tokens' : 'custom');
  const [stopIdx, setStopIdx] = useState(0);
  const isGrad = paint.type === 'linear' || paint.type === 'radial';
  const stops = isGrad ? paint.stops : [];
  const si = Math.min(stopIdx, Math.max(0, stops.length - 1));
  const editing = paint.type === 'solid' ? paint.color : isGrad ? stops[si]?.color ?? '#000000' : '#000000';
  const tokenName = editing.startsWith('$') ? editing.slice(1) : null;
  const hex = toHex(parseColor(resolve(editing)) ?? { r: 0, g: 0, b: 0, a: 1 });

  const setColor = (c: string, phase: Phase) => {
    if (paint.type === 'solid') onChange({ type: 'solid', color: c }, phase);
    else if (isGrad) onChange({ ...paint, stops: stops.map((s, i) => (i === si ? { ...s, color: c } : s)) } as UiPaint, phase);
  };

  const types = TYPES.filter((t) => !allowTypes || allowTypes.includes(t.value));

  return (
    <div class="up-paint">
      <div class="up-paint-head">
        <div class="up-paint-tabs" role="tablist">
          <button type="button" role="tab" aria-selected={tab === 'custom'} class={tab === 'custom' ? 'is-on' : ''} onClick={() => setTab('custom')}>
            {title ?? 'Custom'}
          </button>
          <button type="button" role="tab" aria-selected={tab === 'tokens'} class={tab === 'tokens' ? 'is-on' : ''} onClick={() => setTab('tokens')}>
            Tokens
          </button>
        </div>
        {onClose && <Button icon="x" tip="Close" onClick={onClose} />}
      </div>
      {tab === 'custom' ? (
        <div class="up-paint-body">
          {types.length > 1 && (
            <div class="up-paint-types">
              <Segmented
                value={paint.type}
                options={types.map((t) => ({ value: t.value, icon: t.icon, tip: t.tip }))}
                onChange={(t) => onChange(convertPaint(paint, t, resolve), 'commit')}
                label="Paint type"
              />
              {paint.type === 'linear' && (
                <NumberField
                  value={paint.angle}
                  icon="rotate-cw"
                  suffix="°"
                  width={76}
                  precision={0}
                  tip="Angle"
                  onChange={(v, phase) => onChange({ ...paint, angle: ((v % 360) + 360) % 360 }, phase)}
                />
              )}
              {paint.type === 'linear' && (
                <Button
                  icon="refresh-cw"
                  tip="Flip"
                  onClick={() => onChange({ ...paint, stops: paint.stops.map((s) => ({ ...s, pos: 1 - s.pos })) }, 'commit')}
                />
              )}
            </div>
          )}
          {isGrad && (
            <GradientStops
              stops={stops}
              selected={si}
              resolve={resolve}
              onSelect={setStopIdx}
              onChange={(s, phase, sel) => {
                onChange({ ...paint, stops: s } as UiPaint, phase);
                if (sel != null) setStopIdx(sel);
              }}
            />
          )}
          {paint.type === 'radial' && (
            <div class="up-paint-row">
              <NumberField value={Math.round(paint.cx * 100)} label="X" suffix="%" precision={0} tip="Centre X" onChange={(v, phase) => onChange({ ...paint, cx: v / 100 }, phase)} />
              <NumberField value={Math.round(paint.cy * 100)} label="Y" suffix="%" precision={0} tip="Centre Y" onChange={(v, phase) => onChange({ ...paint, cy: v / 100 }, phase)} />
            </div>
          )}
          {paint.type === 'image' ? (
            <ImageBody paint={paint} images={images} onChange={onChange} />
          ) : (
            <>
              {tokenName ? (
                <div class="up-paint-bound">
                  <Swatch color={hex} size={16} />
                  <span class="up-paint-bound-name">{tokenName}</span>
                  <span class="up-paint-bound-hex up-num">{hex}</span>
                  <Button icon="unlink" tip="Detach token" onClick={() => setColor(hex, 'commit')} />
                </div>
              ) : null}
              <ColorPicker value={hex} onChange={(h, phase) => setColor(h, phase)} />
              {(docColors.length > 0 || tokens.length > 0) && (
                <div class="up-paint-swatches">
                  <div class="up-paint-swatch-title">
                    <span>{docColors.length ? 'On this page' : 'Tokens'}</span>
                  </div>
                  <div class="up-paint-swatch-grid">
                    {(docColors.length ? docColors : tokens.map((t) => `$${t.name}`)).slice(0, 24).map((c) => (
                      <Swatch
                        color={resolve(c)}
                        size={20}
                        tip={c.startsWith('$') ? c.slice(1) : c}
                        selected={c === editing}
                        onClick={() => setColor(c, 'commit')}
                      />
                    ))}
                  </div>
                </div>
              )}
            </>
          )}
        </div>
      ) : (
        <TokenList tokens={tokens} value={tokenName} resolve={resolve} onPick={(name) => setColor(`$${name}`, 'commit')} />
      )}
    </div>
  );
}

function ImageBody({ paint, images, onChange }: { paint: Extract<UiPaint, { type: 'image' }>; images: { src: string; label: string }[]; onChange: (p: UiPaint, phase: Phase) => void }) {
  return (
    <div class="up-paint-image">
      <TextField value={paint.src} icon="image" placeholder="lib:portrait-03 or photo.jpg" onChange={(v) => onChange({ ...paint, src: v }, 'commit')} />
      <Segmented
        full
        value={paint.fit}
        options={[
          { value: 'cover', label: 'Cover' },
          { value: 'contain', label: 'Contain' },
          { value: 'fill', label: 'Fill' },
        ]}
        onChange={(fit) => onChange({ ...paint, fit }, 'commit')}
      />
      {images.length > 0 && (
        <Select
          value={images.some((i) => i.src === paint.src) ? paint.src : null}
          placeholder="Choose from library"
          options={images.map((i) => ({ value: i.src, label: i.label, icon: 'image' as const }))}
          onChange={(src) => onChange({ ...paint, src }, 'commit')}
        />
      )}
    </div>
  );
}

function TokenList({ tokens, value, resolve, onPick }: { tokens: TokenColor[]; value: string | null; resolve: Resolve; onPick: (name: string) => void }) {
  const [q, setQ] = useState('');
  const shown = useMemo(() => {
    if (!q) return tokens.map((t) => ({ t, marks: [] as number[] }));
    return tokens
      .map((t) => {
        const h = fuzzy(q, t.name);
        return h ? { t, marks: h.marks, score: h.score } : null;
      })
      .filter((x): x is { t: TokenColor; marks: number[]; score: number } => !!x)
      .sort((a, b) => b.score - a.score);
  }, [tokens, q]);
  return (
    <div class="up-paint-tokens">
      <div class="up-options-search">
        <Icon name="search" size={14} />
        <input value={q} placeholder="Search tokens" spellcheck={false} data-autofocus onInput={(e) => setQ((e.target as HTMLInputElement).value)} />
      </div>
      <div class="up-paint-token-list">
        {shown.length === 0 && <div class="up-options-empty">{tokens.length ? 'No matches' : 'This document has no colour tokens'}</div>}
        {shown.map(({ t, marks }) => (
          <button type="button" class={`up-paint-token ${value === t.name ? 'is-on' : ''}`} onClick={() => onPick(t.name)}>
            <Swatch color={resolve(`$${t.name}`)} size={16} />
            <span class="up-paint-token-name"><Highlight text={t.name} marks={marks} /></span>
            <span class="up-paint-token-val up-num">{t.value}</span>
            {value === t.name && <Icon name="check" size={14} />}
          </button>
        ))}
      </div>
    </div>
  );
}

export interface GradientStopsProps {
  stops: Stop[];
  selected: number;
  resolve: Resolve;
  onSelect: (i: number) => void;
  onChange: (stops: Stop[], phase: Phase, select?: number) => void;
}

export function GradientStops({ stops, selected, resolve, onSelect, onChange }: GradientStopsProps) {
  const bar = useRef<HTMLDivElement>(null);
  const drag = useRef<{ i: number; moved: boolean; removed: boolean; startY: number } | null>(null);
  const posAt = (clientX: number) => {
    const r = bar.current!.getBoundingClientRect();
    return Math.max(0, Math.min(1, (clientX - r.left - 7) / Math.max(1, r.width - 14)));
  };
  const addAt = (e: PointerEvent) => {
    if ((e.target as HTMLElement).closest('.up-stop')) return;
    const pos = Math.round(posAt(e.clientX) * 100) / 100;
    const c = interpolateAt(stops, pos, resolve, parseColor);
    const next = [...stops, { pos, color: toHex(c) }];
    onChange(next, 'commit', next.length - 1);
  };
  const onDown = (i: number) => (e: PointerEvent) => {
    e.stopPropagation();
    e.preventDefault();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    drag.current = { i, moved: false, removed: false, startY: e.clientY };
    onSelect(i);
    (e.currentTarget as HTMLElement).focus();
  };
  const onMove = (e: PointerEvent) => {
    const d = drag.current;
    if (!d) return;
    d.moved = true;
    const off = Math.abs(e.clientY - d.startY) > 36 && stops.length > 2;
    d.removed = off;
    const pos = Math.round(posAt(e.clientX) * 100) / 100;
    onChange(stops.map((s, j) => (j === d.i ? { ...s, pos } : s)), 'live');
    (e.currentTarget as HTMLElement).classList.toggle('is-leaving', off);
  };
  const onUp = (e: PointerEvent) => {
    const d = drag.current;
    drag.current = null;
    (e.currentTarget as HTMLElement).classList.remove('is-leaving');
    if (!d) return;
    if (d.removed) {
      const next = stops.filter((_, j) => j !== d.i);
      onChange(next, 'commit', Math.max(0, d.i - 1));
    } else if (d.moved) onChange(stops, 'commit');
  };
  return (
    <div class="up-stops">
      <div ref={bar} class="up-stops-bar up-checker" onPointerDown={addAt} {...tipProps('Click to add a stop')}>
        <span class="up-stops-fill" style={{ background: `linear-gradient(90deg, ${stopsCss(stops, resolve)})` }} />
        {stops.map((s, i) => (
          <button
            type="button"
            class={`up-stop ${i === selected ? 'is-selected' : ''}`}
            style={{ left: `calc(7px + (100% - 14px) * ${s.pos})` }}
            aria-label={`Stop ${Math.round(s.pos * 100)}%`}
            onPointerDown={onDown(i)}
            onPointerMove={onMove}
            onPointerUp={onUp}
            onKeyDown={(e) => {
              if ((e.key === 'Delete' || e.key === 'Backspace') && stops.length > 2) {
                e.preventDefault();
                onChange(stops.filter((_, j) => j !== i), 'commit', Math.max(0, i - 1));
              } else if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
                e.preventDefault();
                const d = (e.key === 'ArrowRight' ? 1 : -1) * (e.shiftKey ? 0.1 : 0.01);
                onChange(stops.map((x, j) => (j === i ? { ...x, pos: Math.max(0, Math.min(1, Math.round((x.pos + d) * 100) / 100)) } : x)), 'commit');
              }
            }}
          >
            <i style={{ background: resolve(s.color) }} />
          </button>
        ))}
      </div>
      <div class="up-stops-meta">
        <NumberField
          value={Math.round((stops[selected]?.pos ?? 0) * 100)}
          suffix="%"
          precision={0}
          min={0}
          max={100}
          width={72}
          tip="Stop position"
          icon="arrow-left-right"
          onChange={(v, phase) => onChange(stops.map((x, j) => (j === selected ? { ...x, pos: v / 100 } : x)), phase)}
        />
        <span class="up-stops-hint">{stops.length} stops</span>
        <Button
          icon="minus"
          tip="Remove stop"
          disabled={stops.length <= 2}
          onClick={() => onChange(stops.filter((_, j) => j !== selected), 'commit', Math.max(0, selected - 1))}
        />
      </div>
    </div>
  );
}

export function PaintPreview({ paint, resolve = idResolve, size = 16 }: { paint: UiPaint; resolve?: Resolve; size?: number }) {
  if (paint.type === 'image') {
    return (
      <span class="up-swatch up-paint-preview-img" style={{ width: `${size}px`, height: `${size}px` }}>
        <Icon name="image" size={size - 4} />
      </span>
    );
  }
  return <Swatch color={paintCss(paint, resolve)} size={size} />;
}
