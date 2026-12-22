import { useState } from 'preact/hooks';
import { store } from '../../state/store';
import type { Op, AstNode } from '../../state/types';
import { findAst, printNode } from '../../state/print';
import { Section, Row, Button, Segmented, Checkbox, AlignGrid, Icon, Select, NumberField, type AxisAlign, type MenuItem, type Phase } from '../../ui';
import { common, commonProp, propOf, setProps, fmt, num, docJson, type Target } from '../model';
import { PropNumber, openMenu } from './fields';
import { parsePad, padProps, type Pad } from '../format';
import { isTop, positionable, inAutoLayout, relXY, rotationOf, layoutDir, isContainer, parentDir, isAbs, kindOf, TEXTY } from './context';

const DEVICES: [string, string, number, number][] = [
  ['iphone', 'iPhone', 393, 852],
  ['iphone-se', 'iPhone SE', 375, 667],
  ['iphone-max', 'iPhone Max', 430, 932],
  ['android', 'Android', 412, 915],
  ['ipad', 'iPad', 820, 1180],
  ['laptop', 'Laptop', 1280, 832],
  ['desktop', 'Desktop', 1440, 1024],
  ['web', 'Web page', 1440, 0],
];

export function FrameSection({ list }: { list: Target[] }) {
  const dev = commonProp(list, 'device');
  const w = common(list, (t) => t.rn?.w ?? null);
  const h = common(list, (t) => t.rn?.h ?? null);
  const match = typeof w === 'number' && typeof h === 'number' ? DEVICES.find((d) => d[2] === Math.round(w) && (d[3] === Math.round(h) || d[3] === 0)) : null;
  const value = typeof dev === 'string' ? dev : match ? match[0] : 'custom';
  const portrait = typeof w === 'number' && typeof h === 'number' ? h >= w : true;
  return (
    <Section title="Frame">
      <Row>
        <Select
          value={dev === 'mixed' ? 'mixed' : value}
          icon={value === 'custom' ? 'frame' : DEVICES.find((d) => d[0] === value)?.[2]! > 800 ? 'monitor' : 'smartphone'}
          options={[
            ...DEVICES.map(([v, l, dw, dh]) => ({ value: v, label: l, hint: `${dw} × ${dh || 'hug'}`, group: dw >= 1280 ? 'Desktop' : dw >= 800 ? 'Tablet' : 'Phone' })),
            { value: 'custom', label: 'Custom size', hint: typeof w === 'number' && typeof h === 'number' ? `${Math.round(w)} × ${Math.round(h)}` : '', group: 'Other' },
          ]}
          onChange={(v) => {
            if (v === 'custom') return;
            const d = DEVICES.find((x) => x[0] === v)!;
            setProps(list, { device: null, w: String(d[2]), h: d[3] ? String(d[3]) : 'hug' });
          }}
        />
        <Button
          icon="rotate-ccw"
          tip={portrait ? 'Landscape' : 'Portrait'}
          onClick={() => setProps(list, (t) => (t.rn ? { device: null, w: fmt(t.rn.h), h: fmt(t.rn.w) } : null))}
        />
      </Row>
    </Section>
  );
}

function alignOps(list: Target[], how: 'left' | 'hcenter' | 'right' | 'top' | 'vcenter' | 'bottom'): Op[] {
  const boxes = list.map((t) => ({ t, ...relXY(t), w: t.rn?.w ?? 0, h: t.rn?.h ?? 0, abs: t.rn ? { x: t.rn.m[4], y: t.rn.m[5] } : { x: 0, y: 0 } }));
  if (!boxes.length) return [];
  let ref: { x0: number; y0: number; x1: number; y1: number };
  if (boxes.length === 1) {
    const p = store.parentOf(boxes[0].t.ref);
    if (!p) return [];
    ref = { x0: p.m[4], y0: p.m[5], x1: p.m[4] + p.w, y1: p.m[5] + p.h };
  } else {
    ref = {
      x0: Math.min(...boxes.map((b) => b.abs.x)),
      y0: Math.min(...boxes.map((b) => b.abs.y)),
      x1: Math.max(...boxes.map((b) => b.abs.x + b.w)),
      y1: Math.max(...boxes.map((b) => b.abs.y + b.h)),
    };
  }
  const ops: Op[] = [];
  for (const b of boxes) {
    let ax = b.abs.x;
    let ay = b.abs.y;
    if (how === 'left') ax = ref.x0;
    if (how === 'right') ax = ref.x1 - b.w;
    if (how === 'hcenter') ax = (ref.x0 + ref.x1) / 2 - b.w / 2;
    if (how === 'top') ay = ref.y0;
    if (how === 'bottom') ay = ref.y1 - b.h;
    if (how === 'vcenter') ay = (ref.y0 + ref.y1) / 2 - b.h / 2;
    const props: Record<string, string> = {};
    if (ax !== b.abs.x) props.x = fmt(b.x + ax - b.abs.x);
    if (ay !== b.abs.y) props.y = fmt(b.y + ay - b.abs.y);
    if (Object.keys(props).length) ops.push({ op: 'set', id: b.t.ref.id, props });
  }
  return ops;
}

export function AlignBar({ list }: { list: Target[] }) {
  const ok = list.length > 0 && list.every((t) => positionable(t) && !t.ref.sub) && (list.length > 1 || !isTop(list[0]));
  const run = (how: Parameters<typeof alignOps>[1]) => {
    const ops = alignOps(list, how);
    if (ops.length) store.apply(ops);
  };
  return (
    <div class="up-alignbar">
      <Button icon="align-start-vertical" tip="Align left" kbd="alt+a" disabled={!ok} onClick={() => run('left')} />
      <Button icon="align-center-vertical" tip="Align horizontal centres" kbd="alt+h" disabled={!ok} onClick={() => run('hcenter')} />
      <Button icon="align-end-vertical" tip="Align right" kbd="alt+d" disabled={!ok} onClick={() => run('right')} />
      <span class="up-alignbar-sep" />
      <Button icon="align-start-horizontal" tip="Align top" kbd="alt+w" disabled={!ok} onClick={() => run('top')} />
      <Button icon="align-center-horizontal" tip="Align vertical centres" kbd="alt+v" disabled={!ok} onClick={() => run('vcenter')} />
      <Button icon="align-end-horizontal" tip="Align bottom" kbd="alt+s" disabled={!ok} onClick={() => run('bottom')} />
    </div>
  );
}

export function PositionSection({ list }: { list: Target[] }) {
  const canMove = list.every((t) => positionable(t));
  const inFlow = list.some((t) => inAutoLayout(t));
  const anyChild = list.some((t) => !isTop(t) && !t.ref.sub);
  const abs = common(list, (t) => isAbs(t));
  const freeParent = list.every((t) => parentDir(t) === 'none' || isAbs(t));
  return (
    <Section
      title="Position"
      actions={
        anyChild && (
          <Button
            icon="crosshair"
            tip={abs === true ? 'Return to auto layout' : 'Absolute position'}
            active={abs === true}
            onClick={() => setProps(list, (t) => (isTop(t) ? null : { pos: abs === true ? null : 'abs', x: abs === true ? null : fmt(relXY(t).x), y: abs === true ? null : fmt(relXY(t).y) }))}
          />
        )
      }
    >
      <Row>
        <PropNumber list={list} k="x" label="X" tip="X" disabled={!canMove} fallback={(t) => Math.round(relXY(t).x * 100) / 100} />
        <PropNumber list={list} k="y" label="Y" tip="Y" disabled={!canMove} fallback={(t) => Math.round(relXY(t).y * 100) / 100} />
      </Row>
      <Row>
        <PropNumber list={list} k="rotate" icon="rotate-cw" tip="Rotation" suffix="°" precision={1} fallback={rotationOf} write={(v) => ({ rotate: Math.abs(v % 360) < 0.01 ? null : fmt(((v % 360) + 540) % 360 - 180) })} />
        <span class="up-half">
          <Button icon="rotate-cw" tip="Rotate 90° clockwise" onClick={() => setProps(list, (t) => ({ rotate: fmt((((rotationOf(t) + 90) % 360) + 540) % 360 - 180) || null }))} />
        </span>
      </Row>
      {inFlow && !canMove && <p class="up-note">Placed by auto layout. Use absolute position to move it freely.</p>}
      {freeParent && anyChild && <Constraints list={list} />}
    </Section>
  );
}

function Constraints({ list }: { list: Target[] }) {
  const ch = commonProp(list, 'ch');
  const cv = commonProp(list, 'cv');
  return (
    <div class="up-constraints">
      <ConstraintBox ch={typeof ch === 'string' ? ch : ch === null ? 'left' : null} cv={typeof cv === 'string' ? cv : cv === null ? 'top' : null} onChange={(k, v) => setProps(list, { [k]: v })} />
      <div class="up-constraints-fields">
        <Select
          value={ch === 'mixed' ? 'mixed' : ch ?? 'left'}
          icon="arrow-left-right"
          tip="Horizontal constraint"
          options={[
            { value: 'left', label: 'Left' },
            { value: 'right', label: 'Right' },
            { value: 'lr', label: 'Left and right' },
            { value: 'center', label: 'Center' },
            { value: 'scale', label: 'Scale' },
          ]}
          onChange={(v) => setProps(list, { ch: v === 'left' ? null : v })}
        />
        <Select
          value={cv === 'mixed' ? 'mixed' : cv ?? 'top'}
          icon="arrow-up-down"
          tip="Vertical constraint"
          options={[
            { value: 'top', label: 'Top' },
            { value: 'bottom', label: 'Bottom' },
            { value: 'tb', label: 'Top and bottom' },
            { value: 'center', label: 'Center' },
            { value: 'scale', label: 'Scale' },
          ]}
          onChange={(v) => setProps(list, { cv: v === 'top' ? null : v })}
        />
      </div>
    </div>
  );
}

function ConstraintBox({ ch, cv, onChange }: { ch: string | null; cv: string | null; onChange: (k: 'ch' | 'cv', v: string | null) => void }) {
  const on = (k: string) =>
    (k === 'l' && (ch === 'left' || ch === 'lr')) ||
    (k === 'r' && (ch === 'right' || ch === 'lr')) ||
    (k === 'hc' && ch === 'center') ||
    (k === 't' && (cv === 'top' || cv === 'tb')) ||
    (k === 'b' && (cv === 'bottom' || cv === 'tb')) ||
    (k === 'vc' && cv === 'center');
  const click = (k: string, e: MouseEvent) => {
    if (k === 'l' || k === 'r') {
      const other = k === 'l' ? 'right' : 'left';
      const me = k === 'l' ? 'left' : 'right';
      if (e.shiftKey && (ch === other || ch === 'lr')) onChange('ch', 'lr');
      else onChange('ch', me === 'left' ? null : me);
    } else if (k === 'hc') onChange('ch', 'center');
    else if (k === 't' || k === 'b') {
      const other = k === 't' ? 'bottom' : 'top';
      const me = k === 't' ? 'top' : 'bottom';
      if (e.shiftKey && (cv === other || cv === 'tb')) onChange('cv', 'tb');
      else onChange('cv', me === 'top' ? null : me);
    } else if (k === 'vc') onChange('cv', 'center');
  };
  return (
    <div class="up-cbox" aria-label="Constraints">
      <span class="up-cbox-inner" />
      {(['t', 'b', 'l', 'r', 'hc', 'vc'] as const).map((k) => (
        <button type="button" class={`up-cbox-${k} ${on(k) ? 'is-on' : ''}`} aria-label={`Constraint ${k}`} onClick={(e) => click(k, e)}>
          <i />
        </button>
      ))}
    </div>
  );
}

type Sizing = 'fixed' | 'hug' | 'fill';

function sizingOf(t: Target, k: 'w' | 'h'): Sizing {
  const v = propOf(t, k);
  if (v === 'fill') return 'fill';
  if (v === 'hug') return 'hug';
  if (v != null) return 'fixed';
  const kind = kindOf(t);
  if (kind === 'screen' && k === 'w') return 'fixed';
  if (isContainer(t) || TEXTY.has(kind) || /^[A-Z]/.test(kind)) return 'hug';
  return 'fixed';
}

function SizeMode({ list, k }: { list: Target[]; k: 'w' | 'h' }) {
  const mode = common(list, (t) => sizingOf(t, k));
  const canFill = list.every((t) => !isTop(t));
  const canHug = list.every((t) => isContainer(t) || TEXTY.has(kindOf(t)) || /^[A-Z]/.test(kindOf(t)) || kindOf(t) === 'image');
  const label = mode === 'mixed' ? 'Mixed' : mode === 'fill' ? 'Fill' : mode === 'hug' ? 'Hug' : '';
  return (
    <button
      type="button"
      class={`up-sizemode ${mode === 'fixed' ? 'is-fixed' : ''}`}
      aria-label={`${k === 'w' ? 'Width' : 'Height'} sizing`}
      onClick={(e) => {
        const items: MenuItem[] = [
          { label: `Fixed ${k === 'w' ? 'width' : 'height'}`, checked: mode === 'fixed', hint: '', run: () => setProps(list, (t) => ({ [k]: fmt(t.rn ? (k === 'w' ? t.rn.w : t.rn.h) : 100) })) },
          { label: 'Hug contents', checked: mode === 'hug', disabled: !canHug, run: () => setProps(list, { [k]: 'hug' }) },
          { label: 'Fill container', checked: mode === 'fill', disabled: !canFill, run: () => setProps(list, { [k]: 'fill' }) },
          { separator: true },
          { label: `Add min ${k === 'w' ? 'width' : 'height'}`, run: () => setProps(list, (t) => ({ [`min${k}`]: fmt(t.rn ? (k === 'w' ? t.rn.w : t.rn.h) : 0) })) },
          { label: `Add max ${k === 'w' ? 'width' : 'height'}`, run: () => setProps(list, (t) => ({ [`max${k}`]: fmt(t.rn ? (k === 'w' ? t.rn.w : t.rn.h) : 0) })) },
        ];
        openMenu(e.currentTarget as Element, items, 'bottom-end');
      }}
    >
      {label}
      <Icon name="chevron-down" size={10} />
    </button>
  );
}

const DIRS = [
  { value: 'col', icon: 'arrow-down' as const, tip: 'Vertical layout', kbd: 'shift+v' },
  { value: 'row', icon: 'arrow-right' as const, tip: 'Horizontal layout', kbd: 'shift+h' },
  { value: 'wrap', icon: 'wrap-text' as const, tip: 'Wrap' },
  { value: 'stack', icon: 'layers-2' as const, tip: 'Stack (children on top of each other)' },
];

function dirOf(t: Target): string {
  const d = layoutDir(t) ?? 'col';
  if (d === 'row' && propOf(t, 'wrap') === 'true') return 'wrap';
  return d;
}

function rebuildOps(id: number, edit: (a: AstNode) => void): Op[] {
  const root = docJson.value;
  const a = findAst(root, id);
  const pn = store.parentOf({ id, sub: null });
  if (!a || !pn || pn.sub) return [];
  const parent = pn.id;
  const pa = findAst(root, parent);
  const index = pa?.children?.findIndex((c) => (c as AstNode & { id?: number }).id === id) ?? -1;
  if (index < 0) return [];
  const next = JSON.parse(JSON.stringify(a)) as AstNode;
  edit(next);
  return [{ op: 'delete', id }, { op: 'insert', parent, index, source: printNode(next) }];
}

function setPair(a: AstNode, key: string, value: string | null) {
  const props = (a.props ?? []).filter(([k]) => k !== key);
  if (value != null) props.push([key, value]);
  a.props = props;
}

export function directionOps(list: Target[], dir: string): Op[] {
  const ops: Op[] = [];
  for (const t of list) {
    if (t.ref.sub) continue;
    const kind = kindOf(t);
    const base = dir === 'wrap' ? 'row' : dir;
    const wrap = dir === 'wrap' ? 'true' : null;
    if (kind === 'screen' || kind === 'frame') {
      ops.push({ op: 'set', id: t.ref.id, props: { dir: base === 'col' ? null : base, wrap } });
    } else if (kind === base) {
      ops.push({ op: 'set', id: t.ref.id, props: { wrap } });
    } else {
      ops.push(
        ...rebuildOps(t.ref.id, (a) => {
          a.kind = base;
          setPair(a, 'wrap', wrap);
        }),
      );
    }
  }
  return ops;
}

export function applyDirection(list: Target[], dir: string) {
  const ops = directionOps(list, dir);
  if (!ops.length) return;
  const rebuilt = ops.some((o) => o.op === 'delete');
  store.apply(ops, rebuilt ? { select: 'inserted' } : {});
}

export function removeAutoLayoutOps(list: Target[]): Op[] {
  const ops: Op[] = [];
  for (const t of list) {
    if (t.ref.sub) continue;
    const kind = kindOf(t);
    const pos = new Map<number, [number, number, number, number]>();
    for (const c of store.childrenOf(t.ref)) {
      if (c.sub) continue;
      pos.set(c.id, [c.m[4] - (t.rn?.m[4] ?? 0), c.m[5] - (t.rn?.m[5] ?? 0), c.w, c.h]);
    }
    const place = (a: AstNode) => {
      for (const k of ['wrap', 'gap', 'justify', 'align', 'rowgap']) setPair(a, k, null);
      for (const c of a.children ?? []) {
        const p = pos.get((c as AstNode & { id?: number }).id ?? -1);
        if (!p) continue;
        setPair(c, 'pos', 'abs');
        setPair(c, 'x', fmt(p[0]));
        setPair(c, 'y', fmt(p[1]));
        setPair(c, 'w', fmt(p[2]));
        setPair(c, 'h', fmt(p[3]));
      }
    };
    if (kind === 'screen') {
      const a = findAst(docJson.value, t.ref.id);
      if (!a) continue;
      ops.push({ op: 'set', id: t.ref.id, props: { dir: 'stack', wrap: null, gap: null, justify: null, align: null } });
      for (const c of a.children ?? []) {
        const p = pos.get((c as AstNode & { id?: number }).id ?? -1);
        if (p) ops.push({ op: 'set', id: (c as AstNode & { id: number }).id, props: { pos: 'abs', x: fmt(p[0]), y: fmt(p[1]), w: fmt(p[2]), h: fmt(p[3]) } });
      }
    } else {
      ops.push(
        ...rebuildOps(t.ref.id, (a) => {
          if (a.kind === 'frame') setPair(a, 'dir', 'stack');
          else a.kind = 'stack';
          place(a);
        }),
      );
    }
  }
  return ops;
}

function axisOf(v: string | null, fallback: AxisAlign): AxisAlign {
  return v === 'center' || v === 'end' || v === 'start' ? v : fallback;
}

function Padding({ list }: { list: Target[] }) {
  const pads = list.map((t) => parsePad((k) => propOf(t, k)));
  const same = (i: number) => (pads.every((p) => p[i] === pads[0][i]) ? pads[0][i] : 'mixed');
  const [split, setSplit] = useState(false);
  const sym = pads.every((p) => p[0] === p[2] && p[1] === p[3]);
  const showSplit = split || !sym;
  const write = (f: (p: Pad) => Pad) => (t: Target) => padProps(f(parsePad((k) => propOf(t, k))));
  const raw = commonProp(list, 'pad');
  const padToken = typeof raw === 'string' && raw.startsWith('$') ? raw : null;
  if (padToken) {
    return (
      <Row>
        <PropNumber list={list} k="pad" icon="square-dashed" tip="Padding" tokens={(n) => n.startsWith('space')} />
      </Row>
    );
  }
  const field = (i: number, icon: 'fold-horizontal' | 'fold-vertical' | 'arrow-up-to-line' | 'arrow-down-to-line' | 'between-horizontal-start' | 'between-vertical-start', tip: string, f: (p: Pad, v: number) => Pad) => {
    const v = same(i);
    return (
      <NumberFieldProp
        icon={icon}
        tip={tip}
        value={v}
        onChange={(n, phase) => setProps(list, write((p) => f(p, n)), phase, `pad${i}`)}
      />
    );
  };
  return (
    <>
      {showSplit ? (
        <>
          <Row>
            {field(3, 'between-horizontal-start', 'Left padding', (p, v) => [p[0], p[1], p[2], v])}
            {field(0, 'arrow-up-to-line', 'Top padding', (p, v) => [v, p[1], p[2], p[3]])}
            <Button icon="square-dashed" tip="Same padding on opposite sides" active onClick={() => setSplit(false)} />
          </Row>
          <Row>
            {field(1, 'between-horizontal-start', 'Right padding', (p, v) => [p[0], v, p[2], p[3]])}
            {field(2, 'arrow-down-to-line', 'Bottom padding', (p, v) => [p[0], p[1], v, p[3]])}
            <span class="up-row-spacer" />
          </Row>
        </>
      ) : (
        <Row>
          {field(1, 'fold-horizontal', 'Horizontal padding', (p, v) => [p[0], v, p[2], v])}
          {field(0, 'fold-vertical', 'Vertical padding', (p, v) => [v, p[1], v, p[3]])}
          <Button icon="square-dashed" tip="Padding per side" onClick={() => setSplit(true)} />
        </Row>
      )}
    </>
  );
}

function NumberFieldProp(p: { icon: Parameters<typeof NumberField>[0]['icon']; tip: string; value: number | 'mixed'; onChange: (v: number, phase: Phase) => void }) {
  return <NumberField icon={p.icon} tip={p.tip} value={p.value} min={0} onChange={p.onChange} />;
}

export function LayoutSection({ list }: { list: Target[] }) {
  const containers = list.every((t) => isContainer(t));
  const auto = containers && list.every((t) => (layoutDir(t) ?? 'none') !== 'none');
  const dir = common(list, dirOf);
  const d = typeof dir === 'string' ? dir : 'col';
  const justify = commonProp(list, 'justify');
  const align = commonProp(list, 'align');
  const between = justify === 'between' || justify === 'around' || justify === 'evenly';
  const main = between ? 'start' : axisOf(typeof justify === 'string' ? justify : null, 'start');
  const cross = axisOf(typeof align === 'string' ? align : null, 'start');
  const isRow = d === 'row' || d === 'wrap';
  const h = isRow ? main : cross;
  const v = isRow ? cross : main;
  const clip = common(list, (t) => propOf(t, 'clip') === 'true' || (kindOf(t) === 'screen' && propOf(t, 'clip') !== 'false'));
  return (
    <Section
      title={auto ? 'Auto layout' : 'Layout'}
      actions={
        containers &&
        (auto ? (
          <Button icon="minus" tip="Remove auto layout" kbd="alt+shift+a" onClick={() => store.apply(removeAutoLayoutOps(list))} />
        ) : (
          <Button icon="plus" tip="Add auto layout" kbd="shift+a" onClick={() => applyDirection(list, 'col')} />
        ))
      }
    >
      <Row>
        <PropNumber list={list} k="w" label="W" tip="Width" min={0} fallback={(t) => (t.rn ? Math.round(t.rn.w * 100) / 100 : null)} trailing={<SizeMode list={list} k="w" />} />
        <PropNumber list={list} k="h" label="H" tip="Height" min={0} fallback={(t) => (t.rn ? Math.round(t.rn.h * 100) / 100 : null)} trailing={<SizeMode list={list} k="h" />} />
      </Row>
      {['minw', 'maxw', 'minh', 'maxh'].some((k) => list.some((t) => propOf(t, k) != null)) && (
        <Row>
          {(['minw', 'maxw', 'minh', 'maxh'] as const)
            .filter((k) => list.some((t) => propOf(t, k) != null))
            .map((k) => (
              <PropNumber list={list} k={k} label={k.toUpperCase().replace('MIN', 'Min ').replace('MAX', 'Max ').replace(/ W$/, ' W').replace(/ H$/, ' H')} tip={k} min={0} trailing={<Button icon="x" size="sm" tip="Remove" onClick={() => setProps(list, { [k]: null })} />} />
            ))}
        </Row>
      )}
      {auto && (
        <>
          <div class="up-al">
            <div class="up-al-left">
              <Segmented value={dir === 'mixed' ? 'mixed' : d} options={DIRS} full onChange={(nd) => applyDirection(list, nd)} label="Direction" />
              {d === 'grid' ? (
                <Row>
                  <PropNumber list={list} k="cols" icon="columns-3" tip="Columns" min={1} fallback={() => 2} />
                  <PropNumber list={list} k="gap" icon="between-horizontal-start" tip="Gap" min={0} tokens={(n) => n.startsWith('space')} />
                </Row>
              ) : (
                <PropNumber
                  list={list}
                  k="gap"
                  icon={isRow ? 'between-horizontal-start' : 'between-vertical-start'}
                  tip={between ? 'Gap is automatic (space between)' : 'Gap between items'}
                  placeholder={between ? 'Auto' : undefined}
                  tokens={(n) => n.startsWith('space')}
                  disabled={d === 'stack'}
                  fallback={(t) => t.rn?.layout?.gap ?? 0}
                  trailing={
                    <Button
                      icon="arrow-left-right"
                      size="sm"
                      tip={between ? 'Packed' : 'Space between'}
                      active={between}
                      disabled={d === 'stack'}
                      onClick={() => setProps(list, { justify: between ? null : 'between' })}
                    />
                  }
                />
              )}
            </div>
            <AlignGrid
              dir={isRow ? 'row' : 'col'}
              h={align === 'mixed' || justify === 'mixed' ? null : h}
              v={align === 'mixed' || justify === 'mixed' ? null : v}
              between={between}
              onChange={(nh, nv) => {
                const nm = isRow ? nh : nv;
                const nc = isRow ? nv : nh;
                const props: Record<string, string | null> = { align: nc === 'start' ? null : nc };
                if (!between) props.justify = nm === 'start' ? null : nm;
                setProps(list, props);
              }}
            />
          </div>
          <Padding list={list} />
          <div class="up-row up-row-checks">
            <Checkbox checked={clip === 'mixed' ? 'mixed' : !!clip} onChange={(c) => setProps(list, (t) => ({ clip: c ? (kindOf(t) === 'screen' ? null : 'true') : kindOf(t) === 'screen' ? 'false' : null }))} label="Clip content" />
            {isRow && <Checkbox checked={d === 'wrap'} onChange={(c) => applyDirection(list, c ? 'wrap' : 'row')} label="Wrap" />}
          </div>
        </>
      )}
      {!auto && containers && (
        <div class="up-row up-row-checks">
          <Checkbox checked={clip === 'mixed' ? 'mixed' : !!clip} onChange={(c) => setProps(list, (t) => ({ clip: c ? (kindOf(t) === 'screen' ? null : 'true') : kindOf(t) === 'screen' ? 'false' : null }))} label="Clip content" />
        </div>
      )}
    </Section>
  );
}

export function selectionKindLabel(list: Target[]): string {
  if (!list.length) return '';
  if (list.length > 1) return `${list.length} layers`;
  const t = list[0];
  if (t.ref.sub) return 'Layer in instance';
  const k = kindOf(t);
  if (k === 'screen') return 'Screen';
  if (/^[A-Z]/.test(k)) return `${k} instance`;
  if (isContainer(t)) {
    const d = layoutDir(t);
    if (d === 'none') return 'Free frame';
    if (d === 'stack') return 'Stack';
    if (d === 'grid') return 'Grid';
    return 'Auto layout';
  }
  return { text: 'Text', rect: 'Rectangle', ellipse: 'Ellipse', line: 'Line', image: 'Image', icon: 'Icon', chart: 'Chart', path: 'Vector', polygon: 'Polygon', star: 'Star', divider: 'Divider', spacer: 'Spacer' }[k] ?? k;
}

export { num };
