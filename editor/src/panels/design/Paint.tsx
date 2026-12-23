import { useRef, useState } from 'preact/hooks';
import { Section, Row, Button, Select, NumberField, PaintRow, Popover, Segmented, Icon, type UiPaint, type MenuItem, type Phase } from '../../ui';
import { common, commonProp, propOf, setProps, fmt, colorTokens, docColors, resolveColor, resolveValue, type Target } from '../model';
import { parsePaints, printPaints, parseStroke, printStroke, parseShadows, printShadows, shadowValue, parseRadius, SHADOW_PRESETS, type StrokeV, type ShadowV } from '../format';
import { PropNumber, openMenu } from './fields';
import { kindOf, TEXTY } from './context';
import { hexOf } from '../model';

const BLENDS = ['normal', 'multiply', 'screen', 'overlay', 'darken', 'lighten', 'color-dodge', 'color-burn', 'soft-light', 'hard-light', 'difference', 'exclusion', 'hue', 'saturation', 'color', 'luminosity'];

function title(s: string): string {
  return s[0].toUpperCase() + s.slice(1).replace('-', ' ');
}

export function AppearanceSection({ list }: { list: Target[] }) {
  const radius = common(list, (t) => {
    const r = propOf(t, 'radius');
    return r;
  });
  const radii = list.map((t) => parseRadius(propOf(t, 'radius')) ?? (t.rn ? (t.rn.radius as [number, number, number, number]) : [0, 0, 0, 0]));
  const corners = radii.every((r) => r !== 'full' && Array.isArray(r) && !(r[0] === r[1] && r[1] === r[2] && r[2] === r[3]));
  const [split, setSplit] = useState(false);
  const showSplit = (split || corners) && radius !== 'mixed';
  const hasRadius = list.every((t) => !TEXTY.has(kindOf(t)) && kindOf(t) !== 'line' && kindOf(t) !== 'icon');
  const visible = common(list, (t) => t.rn?.visible !== false);
  const blend = commonProp(list, 'blend');
  const corner = (i: number) => {
    const vals = radii.map((r) => (r === 'full' ? 999 : r[i]));
    return vals.every((v) => v === vals[0]) ? vals[0] : ('mixed' as const);
  };
  const writeCorner = (i: number) => (v: number, phase: Phase) =>
    setProps(
      list,
      (t) => {
        const r = parseRadius(propOf(t, 'radius'));
        const arr: [number, number, number, number] = r === 'full' || r == null ? [0, 0, 0, 0] : [...r];
        arr[i] = v;
        return { radius: arr.every((x) => x === arr[0]) ? fmt(arr[0]) : arr.map(fmt).join(',') };
      },
      phase,
      `radius${i}`,
    );
  return (
    <Section
      title="Appearance"
      actions={
        <>
          <Button
            icon="blend"
            tip={blend && blend !== 'mixed' && blend !== 'normal' ? `Blend: ${title(blend)}` : 'Blend mode'}
            active={!!blend && blend !== 'normal'}
            onClick={(e) =>
              openMenu(
                e.currentTarget as Element,
                BLENDS.flatMap((b, i) => {
                  const item: MenuItem = { label: title(b), checked: (blend ?? 'normal') === b, run: () => setProps(list, { blend: b === 'normal' ? null : b }) };
                  return [1, 3, 5, 9, 11].includes(i) ? [{ separator: true } as MenuItem, item] : [item];
                }),
                'bottom-end',
              )
            }
          />
          <Button
            icon={visible === false ? 'eye-off' : 'eye'}
            tip={visible === false ? 'Show' : 'Hide'}
            kbd="shift+mod+h"
            onClick={() => setProps(list, { visible: visible === false ? null : 'false' })}
          />
        </>
      }
    >
      <Row>
        <PropNumber list={list} k="opacity" icon="contrast" tip="Opacity" scale={100} precision={0} suffix="%" min={0} max={1} fallback={(t) => t.rn?.opacity ?? 1} write={(v) => ({ opacity: v >= 1 ? null : fmt(v) })} />
        {hasRadius && !showSplit && (
          <PropNumber
            list={list}
            k="radius"
            icon="square-round-corner"
            tip="Corner radius"
            min={0}
            tokens={(n) => n.startsWith('radius')}
            placeholder={radius === 'full' ? 'Full' : undefined}
            fallback={(t) => (t.rn ? t.rn.radius[0] : 0)}
            write={(v) => ({ radius: v ? fmt(v) : null })}
          />
        )}
        {hasRadius && showSplit && <span class="up-half" />}
        {hasRadius && <Button icon="scan" tip={showSplit ? 'Same radius on every corner' : 'Radius per corner'} active={showSplit} onClick={() => setSplit(!showSplit)} />}
        {!hasRadius && <span class="up-half" />}
        {!hasRadius && <span class="up-row-spacer" />}
      </Row>
      {hasRadius && showSplit && (
        <>
          <Row>
            <NumberField icon="square-round-corner" tip="Top left" value={corner(0)} min={0} onChange={writeCorner(0)} />
            <NumberField icon="square-round-corner" tip="Top right" value={corner(1)} min={0} onChange={writeCorner(1)} class="up-flip-x" />
            <span class="up-row-spacer" />
          </Row>
          <Row>
            <NumberField icon="square-round-corner" tip="Bottom left" value={corner(3)} min={0} onChange={writeCorner(3)} class="up-flip-y" />
            <NumberField icon="square-round-corner" tip="Bottom right" value={corner(2)} min={0} onChange={writeCorner(2)} class="up-flip-xy" />
            <span class="up-row-spacer" />
          </Row>
        </>
      )}
    </Section>
  );
}

function paintKey(t: Target): 'fill' | 'color' {
  const k = kindOf(t);
  return TEXTY.has(k) || k === 'icon' ? 'color' : 'fill';
}

function fallbackPaints(t: Target, key: 'fill' | 'color'): UiPaint[] {
  const rn = t.rn;
  if (!rn) return [];
  if (key === 'color') {
    const c = rn.text?.runs[0]?.c ?? rn.shape?.paths[0]?.stroke ?? null;
    if (typeof c === 'string') return [{ type: 'solid', color: hexOf(c) }];
    return [];
  }
  return rn.fills.map((f): UiPaint => {
    if (f.t === 'solid') return { type: 'solid', color: hexOf(f.c) };
    if (f.t === 'linear') return { type: 'linear', angle: f.angle, stops: f.stops.map(([pos, color]) => ({ pos, color: hexOf(color) })) };
    if (f.t === 'radial') return { type: 'radial', cx: f.cx, cy: f.cy, stops: f.stops.map(([pos, color]) => ({ pos, color: hexOf(color) })) };
    return { type: 'image', src: f.src, fit: f.fit };
  });
}

function paintsOf(t: Target, key: 'fill' | 'color'): { list: UiPaint[]; authored: boolean } {
  const v = propOf(t, key);
  if (v != null) return { list: parsePaints(v), authored: true };
  return { list: fallbackPaints(t, key), authored: false };
}

const hidden = new Map<string, UiPaint[]>();

export function FillSection({ list }: { list: Target[] }) {
  const key = common(list, paintKey);
  if (key === 'mixed' || key == null) return null;
  const all = list.map((t) => paintsOf(t, key));
  const same = all.every((a) => JSON.stringify(a.list) === JSON.stringify(all[0].list));
  const paints = same ? all[0].list : [];
  const authored = all.some((a) => a.authored);
  const write = (next: UiPaint[], phase?: Phase) => setProps(list, { [key]: key === 'color' ? (next[0] ? printPaints(next.slice(0, 1)) : null) : printPaints(next) }, phase, key);
  const isText = key === 'color';
  const hk = list.map((t) => t.ref.id).join(',');
  const hid = hidden.get(hk) ?? [];
  return (
    <Section
      title={isText ? 'Fill' : 'Fill'}
      empty={same && !paints.length && !hid.length}
      actions={
        <>
          <Button
            icon="swatch-book"
            tip="Colour tokens"
            onClick={(e) => openMenu(e.currentTarget as Element, tokenMenu((name) => write([{ type: 'solid', color: `$${name}` } as UiPaint, ...(isText ? [] : paints.slice(1))])), 'bottom-end')}
          />
          {(!isText || !paints.length) && (
            <Button
              icon="plus"
              tip="Add fill"
              onClick={() => write(same ? [...paints, { type: 'solid', color: paints.length ? '#000000' : isText ? '#000000' : '#FFFFFF' }] : [{ type: 'solid', color: '#D9D9D9' }])}
            />
          )}
        </>
      }
    >
      {!same && (
        <div class="up-mixed-note">
          <span>Mixed fills</span>
          <Button size="sm" variant="secondary" onClick={() => write([{ type: 'solid', color: '#D9D9D9' }])}>
            Replace
          </Button>
        </div>
      )}
      {same &&
        paints.map((p, i) => (
          <PaintRow
            paint={p}
            resolve={resolveColor}
            tokens={colorTokens.value}
            docColors={docColors.value}
            allowTypes={isText ? ['solid', 'linear'] : undefined}
            onChange={(np, phase) => write(paints.map((x, j) => (j === i ? np : x)), phase)}
            onRemove={() => write(paints.filter((_, j) => j !== i))}
            onToggleVisible={() => {
              hidden.set(hk, [...hid, p]);
              write(paints.filter((_, j) => j !== i));
            }}
          />
        ))}
      {hid.map((p, i) => (
        <PaintRow
          paint={p}
          visible={false}
          resolve={resolveColor}
          onChange={() => {}}
          onToggleVisible={() => {
            hidden.set(hk, hid.filter((_, j) => j !== i));
            write([...paints, p]);
          }}
          onRemove={() => {
            hidden.set(hk, hid.filter((_, j) => j !== i));
            write(paints);
          }}
        />
      ))}
      {same && !authored && paints.length > 0 && <p class="up-note">From the component or style. Editing writes an override.</p>}
    </Section>
  );
}

function tokenMenu(pick: (name: string) => void): MenuItem[] {
  const toks = colorTokens.value;
  if (!toks.length) return [{ label: 'No colour tokens in this document', disabled: true }];
  const group = (heading: string, list: typeof toks): MenuItem[] => (list.length ? [{ heading }, ...list.map((t) => ({ label: t.name, swatch: t.value, hint: t.value, run: () => pick(t.name) }))] : []);
  return [...group('Colour tokens', toks.filter((t) => !t.kit)), ...group('Kit colours', toks.filter((t) => t.kit))];
}

const SIDES = [
  { value: 'all', label: 'All sides' },
  { value: 'top', label: 'Top' },
  { value: 'bottom', label: 'Bottom' },
  { value: 'left', label: 'Left' },
  { value: 'right', label: 'Right' },
  { value: 'top,bottom', label: 'Top and bottom' },
  { value: 'left,right', label: 'Left and right' },
];

export function StrokeSection({ list }: { list: Target[] }) {
  const raw = commonProp(list, 'stroke');
  const s = typeof raw === 'string' ? parseStroke(raw) : null;
  const fallback: StrokeV | null = raw == null && list[0]?.rn?.strokes[0] && list[0].rn.strokes[0].paint.t === 'solid' ? { w: list[0].rn.strokes[0].w, color: hexOf(list[0].rn.strokes[0].paint.c), align: list[0].rn.strokes[0].align } : null;
  const cur = s ?? fallback;
  const write = (n: StrokeV | null, phase?: Phase) => setProps(list, { stroke: n ? printStroke(n) : null }, phase, 'stroke');
  const sides = commonProp(list, 'sides');
  const dash = commonProp(list, 'dash');
  const isLine = list.every((t) => kindOf(t) === 'line' || kindOf(t) === 'path' || kindOf(t) === 'icon');
  return (
    <Section
      title="Stroke"
      empty={!cur && raw !== 'mixed'}
      actions={!cur && raw !== 'mixed' && <Button icon="plus" tip="Add stroke" onClick={() => write({ w: 1, color: '#E4E4E7', align: 'inside' })} />}
    >
      {raw === 'mixed' && (
        <div class="up-mixed-note">
          <span>Mixed strokes</span>
          <Button size="sm" variant="secondary" onClick={() => write({ w: 1, color: '#E4E4E7', align: 'inside' })}>
            Replace
          </Button>
        </div>
      )}
      {cur && (
        <>
          <PaintRow
            paint={{ type: 'solid', color: cur.color }}
            resolve={resolveColor}
            tokens={colorTokens.value}
            docColors={docColors.value}
            allowTypes={['solid']}
            onChange={(p, phase) => p.type === 'solid' && write({ ...cur, color: p.color }, phase)}
            onRemove={() => write(null)}
          />
          <Row>
            {!isLine && (
              <Select
                value={cur.align}
                options={[
                  { value: 'inside', label: 'Inside' },
                  { value: 'center', label: 'Center' },
                  { value: 'outside', label: 'Outside' },
                ]}
                onChange={(a) => write({ ...cur, align: a as StrokeV['align'] })}
              />
            )}
            <NumberField icon="minus" tip="Stroke weight" value={cur.w} min={0} precision={2} onChange={(v, phase) => write({ ...cur, w: v }, phase)} />
            <Button
              icon="square-dashed"
              tip="Dashes"
              active={typeof dash === 'string'}
              onClick={() => setProps(list, { dash: dash == null ? '4,4' : null })}
            />
          </Row>
          {(typeof dash === 'string' || !isLine) && (
            <Row>
              {typeof dash === 'string' && <DashField list={list} value={dash} />}
              {!isLine && (
                <Select
                  value={sides === 'mixed' ? 'mixed' : sides ?? 'all'}
                  icon="square-dashed-bottom"
                  tip="Sides"
                  options={SIDES}
                  onChange={(v) => setProps(list, { sides: v === 'all' ? null : v })}
                />
              )}
            </Row>
          )}
        </>
      )}
    </Section>
  );
}

function DashField({ list, value }: { list: Target[]; value: string }) {
  const [d, g] = value.split(',').map((x) => parseFloat(x) || 0);
  return (
    <>
      <NumberField label="Dash" value={d} min={0} width={88} onChange={(v, phase) => setProps(list, { dash: `${fmt(v)},${fmt(g ?? v)}` }, phase, 'dash')} />
      <NumberField label="Gap" value={g ?? d} min={0} width={80} onChange={(v, phase) => setProps(list, { dash: `${fmt(d)},${fmt(v)}` }, phase, 'dash')} />
    </>
  );
}

type EffectRow = { kind: 'shadow' | 'inner'; i: number; v: ShadowV | { preset: string } } | { kind: 'blur' | 'bgblur'; v: number };

function effectsOf(t: Target): EffectRow[] {
  const out: EffectRow[] = [];
  parseShadows(propOf(t, 'shadow')).forEach((v, i) => out.push({ kind: 'shadow', i, v }));
  parseShadows(propOf(t, 'inner')).forEach((v, i) => out.push({ kind: 'inner', i, v }));
  const b = propOf(t, 'blur');
  if (b != null) out.push({ kind: 'blur', v: parseFloat(resolveValue(b)) || 0 });
  const bb = propOf(t, 'bgblur');
  if (bb != null) out.push({ kind: 'bgblur', v: parseFloat(resolveValue(bb)) || 0 });
  return out;
}

const EFFECT_LABEL = { shadow: 'Drop shadow', inner: 'Inner shadow', blur: 'Layer blur', bgblur: 'Background blur' };

export function EffectsSection({ list }: { list: Target[] }) {
  const all = list.map(effectsOf);
  const same = all.every((a) => JSON.stringify(a) === JSON.stringify(all[0]));
  const rows = same ? all[0] : [];
  const add = (kind: EffectRow['kind']) => {
    if (kind === 'shadow' || kind === 'inner') {
      setProps(list, (t) => {
        const cur = parseShadows(propOf(t, kind));
        return { [kind]: printShadows([...cur, kind === 'shadow' ? { x: 0, y: 4, blur: 12, spread: 0, color: '#0000001A' } : { x: 0, y: 1, blur: 2, spread: 0, color: '#0000000F' }]) };
      });
    } else setProps(list, { [kind]: kind === 'blur' ? '4' : '24' });
  };
  return (
    <Section
      title="Effects"
      empty={same && !rows.length}
      actions={
        <Button
          icon="plus"
          tip="Add effect"
          onClick={(e) =>
            openMenu(e.currentTarget as Element, [
              { label: 'Drop shadow', run: () => add('shadow') },
              { label: 'Inner shadow', run: () => add('inner') },
              { label: 'Layer blur', run: () => add('blur') },
              { label: 'Background blur', run: () => add('bgblur') },
            ], 'bottom-end')
          }
        />
      }
    >
      {!same && (
        <div class="up-mixed-note">
          <span>Mixed effects</span>
        </div>
      )}
      {rows.map((r) => (
        <EffectRowView list={list} row={r} />
      ))}
    </Section>
  );
}

function EffectRowView({ list, row }: { list: Target[]; row: EffectRow }) {
  const btn = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);
  const remove = () => {
    if (row.kind === 'blur' || row.kind === 'bgblur') setProps(list, { [row.kind]: null });
    else setProps(list, (t) => ({ [row.kind]: printShadows(parseShadows(propOf(t, row.kind)).filter((_, j) => j !== (row as { i: number }).i)) }));
  };
  const writeShadow = (v: ShadowV | { preset: string }, phase?: Phase) =>
    setProps(list, (t) => {
      const cur = parseShadows(propOf(t, row.kind));
      cur[(row as { i: number }).i] = v;
      return { [row.kind]: printShadows(cur) };
    }, phase, `${row.kind}${(row as { i?: number }).i ?? ''}`);
  const raw = row.kind === 'shadow' || row.kind === 'inner' ? row.v : null;
  const sv = raw ? shadowValue(raw, resolveValue) : null;
  return (
    <div class="up-effect">
      <div class="up-effect-main">
        <button ref={btn} type="button" class="up-effect-icon" onClick={() => setOpen(!open)} aria-label="Effect settings">
          <Icon name={row.kind === 'shadow' ? 'square' : row.kind === 'inner' ? 'square-dot' : row.kind === 'blur' ? 'droplet' : 'circle-dashed'} size={14} />
        </button>
        <Select
          variant="ghost"
          value={row.kind}
          options={(['shadow', 'inner', 'blur', 'bgblur'] as const).map((k) => ({ value: k, label: EFFECT_LABEL[k] }))}
          onChange={(k) => {
            if (k === row.kind) return;
            const props: Record<string, string | null> = {};
            if (row.kind === 'blur' || row.kind === 'bgblur') props[row.kind] = null;
            if (k === 'blur' || k === 'bgblur') props[k] = sv ? fmt(sv.blur) : String((row as { v: number }).v);
            setProps(list, (t) => {
              const p = { ...props };
              if (row.kind === 'shadow' || row.kind === 'inner') p[row.kind] = printShadows(parseShadows(propOf(t, row.kind)).filter((_, j) => j !== (row as { i: number }).i));
              if (k === 'shadow' || k === 'inner') p[k] = printShadows([...parseShadows(propOf(t, k)), sv ?? { x: 0, y: 4, blur: (row as { v: number }).v, spread: 0, color: '#0000001A' }]);
              return p;
            });
          }}
        />
        {(row.kind === 'blur' || row.kind === 'bgblur') && (
          <NumberField value={row.v} min={0} width={56} tip="Radius" onChange={(v, phase) => setProps(list, { [row.kind]: fmt(v) }, phase, row.kind)} />
        )}
        {sv && raw && <span class="up-effect-sum up-num">{'preset' in raw ? raw.preset : `${fmt(sv.x)}, ${fmt(sv.y)}, ${fmt(sv.blur)}`}</span>}
      </div>
      <Button icon="minus" tip="Remove effect" onClick={remove} />
      {sv && (
        <Popover open={open} anchor={btn.current} onClose={() => setOpen(false)} placement="left-start" offset={20} class="up-effect-pop">
          <div class="up-effect-pop-head">
            <span>{EFFECT_LABEL[row.kind]}</span>
            <Button icon="x" tip="Close" onClick={() => setOpen(false)} />
          </div>
          <div class="up-effect-pop-body">
            {raw && 'preset' in raw && (
              <Row>
                <Segmented
                  full
                  value={raw.preset in SHADOW_PRESETS ? raw.preset : 'custom'}
                  options={[...Object.keys(SHADOW_PRESETS).map((k) => ({ value: k, label: k })), { value: 'custom', label: 'Custom' }]}
                  onChange={(v) => writeShadow(v === 'custom' ? sv : { preset: v })}
                />
              </Row>
            )}
            <Row>
              <NumberField label="X" value={sv.x} onChange={(v, phase) => writeShadow({ ...sv, x: v }, phase)} />
              <NumberField label="Y" value={sv.y} onChange={(v, phase) => writeShadow({ ...sv, y: v }, phase)} />
            </Row>
            <Row>
              <NumberField icon="droplet" tip="Blur" value={sv.blur} min={0} onChange={(v, phase) => writeShadow({ ...sv, blur: v }, phase)} />
              <NumberField icon="maximize-2" tip="Spread" value={sv.spread} onChange={(v, phase) => writeShadow({ ...sv, spread: v }, phase)} />
            </Row>
            <PaintRow
              paint={{ type: 'solid', color: sv.color }}
              resolve={resolveColor}
              tokens={colorTokens.value}
              docColors={docColors.value}
              allowTypes={['solid']}
              onChange={(p, phase) => p.type === 'solid' && writeShadow({ ...sv, color: p.color }, phase)}
            />
          </div>
        </Popover>
      )}
    </div>
  );
}
