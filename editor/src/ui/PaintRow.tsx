import { useRef, useState } from 'preact/hooks';
import { Button } from './Button';
import { Popover } from './Popover';
import { PaintPicker, PaintPreview } from './PaintPicker';
import { NumberField, type Phase } from './NumberField';
import { parseColor, toHex } from './color';
import { tipProps } from './Tooltip';
import type { UiPaint, TokenColor, Resolve } from './paint';
import './paintrow.css';

export interface PaintRowProps {
  paint: UiPaint;
  onChange: (p: UiPaint, phase: Phase) => void;
  visible?: boolean;
  onToggleVisible?: () => void;
  onRemove?: () => void;
  tokens?: TokenColor[];
  docColors?: string[];
  images?: { src: string; label: string }[];
  resolve?: Resolve;
  allowTypes?: UiPaint['type'][];
  mixed?: boolean;
  pickerTitle?: string;
}

const id: Resolve = (c) => c;

function label(p: UiPaint, resolve: Resolve): { text: string; token: boolean } {
  if (p.type === 'solid') {
    if (p.color.startsWith('$')) return { text: p.color.slice(1), token: true };
    const c = parseColor(resolve(p.color));
    return { text: c ? toHex({ ...c, a: 1 }).slice(1) : p.color, token: false };
  }
  if (p.type === 'linear') return { text: 'Linear', token: false };
  if (p.type === 'radial') return { text: 'Radial', token: false };
  return { text: p.src ? p.src.replace(/^lib:/, '') : 'Image', token: false };
}

export function PaintRow(p: PaintRowProps) {
  const resolve = p.resolve ?? id;
  const sw = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);
  const l = label(p.paint, resolve);
  const solid = p.paint.type === 'solid' ? parseColor(resolve(p.paint.color)) : null;
  const hidden = p.visible === false;
  return (
    <div class={`up-paintrow ${hidden ? 'is-hidden' : ''} ${open ? 'is-open' : ''}`}>
      <div class="up-paintrow-main">
        <button ref={sw} type="button" class="up-paintrow-swatch" onClick={() => setOpen(!open)} {...tipProps('Edit paint')}>
          <PaintPreview paint={p.paint} resolve={resolve} size={16} />
        </button>
        <button type="button" class={`up-paintrow-label ${l.token ? 'is-token' : ''}`} onClick={() => setOpen(!open)}>
          {p.mixed ? <span class="up-faint">Mixed</span> : l.text}
        </button>
        {solid && !p.mixed && p.paint.type === 'solid' && !p.paint.color.startsWith('$') && (
          <NumberField
            class="up-paintrow-alpha"
            value={Math.round(solid.a * 100)}
            suffix="%"
            min={0}
            max={100}
            precision={0}
            width={52}
            onChange={(v, phase) => p.onChange({ type: 'solid', color: toHex({ ...solid, a: v / 100 }) }, phase)}
          />
        )}
      </div>
      {p.onToggleVisible && <Button icon={hidden ? 'eye-off' : 'eye'} tip={hidden ? 'Show' : 'Hide'} onClick={p.onToggleVisible} />}
      {p.onRemove && <Button icon="minus" tip="Remove" onClick={p.onRemove} />}
      <Popover open={open} anchor={sw.current} onClose={() => setOpen(false)} placement="left-start" offset={20} class="up-paintrow-pop">
        <PaintPicker
          paint={p.paint}
          onChange={p.onChange}
          tokens={p.tokens}
          docColors={p.docColors}
          images={p.images}
          resolve={resolve}
          allowTypes={p.allowTypes}
          title={p.pickerTitle}
          onClose={() => setOpen(false)}
        />
      </Popover>
    </div>
  );
}
