import { render } from 'preact';
import { useState } from 'preact/hooks';
import '../../src/theme/theme';
import {
  Icon, Mark, Button, NumberField, TextField, Select, Segmented, Switch, Checkbox, Section, Row, Tabs, Tree, PaintPicker,
  PaintRow, AlignGrid, MenuList, OptionList, UiLayer, toast, openPalette, registerPaletteSource, openContextMenu, Kbd,
  type TreeRow, type UiPaint, type AxisAlign,
} from '../../src/ui';
import { setTheme } from '../../src/theme/theme';
import './gallery.css';

const TOKENS = [
  { name: 'bg', value: '#FFFFFF' },
  { name: 'surface', value: '#F6F6F8' },
  { name: 'ink', value: '#0B0B0C' },
  { name: 'muted', value: '#6B6B76' },
  { name: 'accent', value: '#5B5BD6' },
  { name: 'teal', value: '#12A594' },
  { name: 'amber', value: '#FFB224' },
  { name: 'rose', value: '#E54666' },
  { name: 'line', value: '#E4E4E7' },
  { name: 'success', value: '#30A46C' },
];
const resolve = (c: string) => (c.startsWith('$') ? TOKENS.find((t) => t.name === c.slice(1))?.value ?? '#000' : c);
const DOC = ['$accent', '$ink', '$muted', '$surface', '#FF5A5F', '#12A594', '#FFB224', '#0EA5E9', '#F4F4F5', '#18181B', '#A78BFA', '#FDE68A'];

const LAYERS: Omit<TreeRow, 'selected' | 'expanded'>[] = [
  { key: 'home', depth: 0, label: 'Home', icon: 'frame', tone: 'screen', expandable: true },
  { key: 'page', depth: 1, label: 'page', icon: 'rows-3', expandable: true, droppable: true },
  { key: 'top', depth: 2, label: 'top', icon: 'columns-3', expandable: true, droppable: true },
  { key: 'avatar', depth: 3, label: 'avatar', icon: 'image', expandable: false },
  { key: 'greet', depth: 3, label: 'greeting', icon: 'type', expandable: false },
  { key: 'bell', depth: 3, label: 'IconButton', icon: 'diamond', tone: 'component', expandable: false },
  { key: 'balance', depth: 2, label: 'balance', icon: 'rows-3', expandable: true, droppable: true },
  { key: 'label', depth: 3, label: 'label', icon: 'type', expandable: false },
  { key: 'amount', depth: 3, label: 'amount', icon: 'type', expandable: false },
  { key: 'chart', depth: 3, label: 'spend', icon: 'chart-column', expandable: false },
  { key: 'actions', depth: 2, label: 'actions', icon: 'columns-3', expandable: true, droppable: true },
  { key: 'send', depth: 3, label: 'Button', icon: 'diamond', tone: 'component', expandable: false },
  { key: 'request', depth: 3, label: 'Button', icon: 'diamond', tone: 'component', expandable: false, hidden: true },
  { key: 'list', depth: 2, label: 'transactions', icon: 'rows-3', expandable: true, droppable: true },
  { key: 'bg', depth: 1, label: 'backdrop', icon: 'square', expandable: false, locked: true },
  { key: 'tabbar', depth: 1, label: 'TabBar', icon: 'diamond', tone: 'component', expandable: false },
  { key: 'settings', depth: 0, label: 'Settings', icon: 'frame', tone: 'screen', expandable: true },
  { key: 'button-c', depth: 0, label: 'Button', icon: 'component', tone: 'component', expandable: true },
];

function LayerDemo() {
  const [sel, setSel] = useState<string[]>(['balance']);
  const [open, setOpen] = useState<Set<string>>(new Set(['home', 'page', 'top', 'balance', 'actions']));
  const [order, setOrder] = useState(LAYERS);
  const rows: TreeRow[] = [];
  const skip: number[] = [];
  for (const l of order) {
    while (skip.length && l.depth <= skip[skip.length - 1]) skip.pop();
    if (skip.length) continue;
    const isOpen = open.has(l.key);
    const inSel = rows.some((r) => r.selected && r.depth < l.depth) && !sel.includes(l.key);
    rows.push({ ...l, selected: sel.includes(l.key), expanded: isOpen, inSelected: inSel && sel.length > 0 && rows.slice().reverse().find((r) => r.depth < l.depth)?.selected === true || (inSel && isAncestorSelected(rows, l.depth)) });
    if (l.expandable && !isOpen) skip.push(l.depth);
  }
  return (
    <Tree
      rows={rows}
      label="Layers"
      onSelect={(k, m) => setSel(m.shift || m.meta ? [...sel, k] : [k])}
      onToggle={(k) => {
        const n = new Set(open);
        n.has(k) ? n.delete(k) : n.add(k);
        setOpen(n);
      }}
      onRename={(k, name) => setOrder(order.map((l) => (l.key === k ? { ...l, label: name } : l)))}
      onToggleHidden={(k) => setOrder(order.map((l) => (l.key === k ? { ...l, hidden: !l.hidden } : l)))}
      onToggleLocked={(k) => setOrder(order.map((l) => (l.key === k ? { ...l, locked: !l.locked } : l)))}
      onMove={(keys, target, pos) => toast(`Moved ${keys.join(', ')} ${pos} ${target}`)}
      onContextMenu={(k, e) =>
        openContextMenu(e, [
          { label: 'Copy', shortcut: 'mod+c', run: () => {} },
          { label: 'Paste here', shortcut: 'mod+v', run: () => {} },
          { separator: true },
          { label: 'Frame selection', shortcut: 'mod+alt+g', run: () => {} },
          { label: 'Add auto layout', shortcut: 'shift+a', run: () => {} },
          { label: 'Create component', shortcut: 'mod+alt+k', icon: 'component', run: () => {} },
          { separator: true },
          { label: 'Rename', shortcut: 'mod+r', run: () => {} },
          { label: 'Delete', danger: true, shortcut: 'delete', run: () => toast(`Deleted ${k}`) },
        ])
      }
    />
  );
}

function isAncestorSelected(rows: TreeRow[], depth: number): boolean {
  let d = depth;
  for (let i = rows.length - 1; i >= 0; i--) {
    if (rows[i].depth < d) {
      if (rows[i].selected) return true;
      d = rows[i].depth;
    }
  }
  return false;
}

function DesignDemo() {
  const [x, setX] = useState(24);
  const [y, setY] = useState(132);
  const [w, setW] = useState(345);
  const [h, setH] = useState<number | 'mixed'>(184);
  const [dir, setDir] = useState<'col' | 'row' | 'wrap'>('col');
  const [al, setAl] = useState<{ h: AxisAlign; v: AxisAlign }>({ h: 'start', v: 'start' });
  const [gap, setGap] = useState(12);
  const [fills, setFills] = useState<UiPaint[]>([
    { type: 'solid', color: '$surface' },
    { type: 'linear', angle: 160, stops: [{ pos: 0, color: '#FFFFFF24' }, { pos: 1, color: '#FFFFFF00' }] },
  ]);
  const [stroke, setStroke] = useState<UiPaint>({ type: 'solid', color: '#E4E4E7' });
  const [clip, setClip] = useState(true);
  const [opacity, setOpacity] = useState(1);
  return (
    <div class="g-panel">
      <Tabs value="design" tabs={[{ value: 'design', label: 'Design' }, { value: 'code', label: 'Code' }, { value: 'checks', label: 'Checks' }]} onChange={() => {}} trailing={<Button icon="ellipsis" tip="More" />} />
      <div class="g-sel-head">
        <Icon name="rows-3" size={14} />
        <span class="g-sel-name">balance</span>
        <span class="g-sel-kind">Auto layout</span>
      </div>
      <Section title="Position">
        <Row>
          <NumberField label="X" value={x} onChange={(v) => setX(v)} tip="X" />
          <NumberField label="Y" value={y} onChange={(v) => setY(v)} tip="Y" />
          <Button icon="rotate-cw" tip="Rotate 90°" />
        </Row>
      </Section>
      <Section title="Layout" actions={<Button icon="square-dashed" tip="Remove auto layout" kbd="alt+shift+a" />}>
        <Row>
          <NumberField label="W" value={w} onChange={(v) => setW(v)} trailing={<SizeMode mode="fill" />} />
          <NumberField label="H" value={h} onChange={(v) => setH(v)} trailing={<SizeMode mode="hug" />} />
        </Row>
        <div class="g-al">
          <div class="g-al-left">
            <Segmented
              value={dir}
              onChange={setDir}
              options={[
                { value: 'col', icon: 'arrow-down', tip: 'Vertical' },
                { value: 'row', icon: 'arrow-right', tip: 'Horizontal' },
                { value: 'wrap', icon: 'wrap-text', tip: 'Wrap' },
              ]}
            />
            <NumberField icon="between-vertical-start" value={gap} onChange={(v) => setGap(v)} tip="Gap between items" />
          </div>
          <AlignGrid dir={dir === 'col' ? 'col' : 'row'} h={al.h} v={al.v} onChange={(hh, vv) => setAl({ h: hh, v: vv })} />
        </div>
        <Row>
          <NumberField icon="fold-horizontal" value={20} onChange={() => {}} tip="Horizontal padding" />
          <NumberField icon="fold-vertical" value={'mixed'} onChange={() => {}} tip="Vertical padding" />
          <Button icon="scaling" tip="Individual padding" />
        </Row>
        <Checkbox checked={clip} onChange={setClip} label="Clip content" />
      </Section>
      <Section title="Layer">
        <Row>
          <Select
            value="normal"
            icon="blend"
            options={['normal', 'multiply', 'screen', 'overlay', 'darken', 'lighten', 'color-dodge', 'color-burn', 'soft-light', 'hard-light', 'difference', 'exclusion', 'hue', 'saturation', 'color', 'luminosity'].map((b) => ({ value: b, label: b[0].toUpperCase() + b.slice(1).replace('-', ' ') }))}
            onChange={() => {}}
          />
          <NumberField icon="contrast" value={opacity} scale={100} precision={0} suffix="%" min={0} max={1} width={84} onChange={(v) => setOpacity(v)} tip="Opacity" />
          <Button icon="eye" tip="Hide" kbd="shift+mod+h" />
        </Row>
      </Section>
      <Section title="Fill" actions={<><Button icon="grid-3x3" tip="Styles" /><Button icon="plus" tip="Add fill" /></>}>
        {fills.map((f, i) => (
          <PaintRow
            paint={f}
            resolve={resolve}
            tokens={TOKENS}
            docColors={DOC}
            onChange={(p) => setFills(fills.map((x, j) => (i === j ? p : x)))}
            onToggleVisible={() => {}}
            onRemove={() => setFills(fills.filter((_, j) => j !== i))}
          />
        ))}
      </Section>
      <Section title="Stroke" actions={<Button icon="plus" tip="Add stroke" />}>
        <PaintRow paint={stroke} resolve={resolve} tokens={TOKENS} docColors={DOC} onChange={(p) => setStroke(p)} onToggleVisible={() => {}} onRemove={() => {}} />
        <Row>
          <Select value="inside" options={[{ value: 'inside', label: 'Inside' }, { value: 'center', label: 'Center' }, { value: 'outside', label: 'Outside' }]} onChange={() => {}} />
          <NumberField icon="minus" value={1} onChange={() => {}} tip="Stroke weight" />
          <Button icon="square-dashed" tip="Dashes" />
        </Row>
      </Section>
      <Section title="Effects" actions={<Button icon="plus" tip="Add effect" />} empty />
      <Section title="Export" actions={<Button icon="plus" tip="Add export" />} empty />
    </div>
  );
}

function SizeMode({ mode }: { mode: 'fill' | 'hug' | 'fixed' }) {
  return <span class={`g-size-mode is-${mode}`}>{mode === 'fill' ? 'Fill' : mode === 'hug' ? 'Hug' : ''}</span>;
}

function TextDemo() {
  return (
    <div class="g-panel">
      <Section title="Text" actions={<Button icon="sliders-horizontal" tip="Type settings" />}>
        <Select
          value="Inter"
          searchable
          options={['Inter', 'Geist', 'Manrope', 'Plus Jakarta Sans', 'DM Sans', 'Space Grotesk', 'Instrument Serif', 'Fraunces', 'Newsreader', 'JetBrains Mono', 'Geist Mono'].map((f) => ({ value: f, label: f, preview: (l) => <span style={{ fontFamily: `'${f}', var(--font)` }}>{l}</span> }))}
          onChange={() => {}}
        />
        <Row>
          <Select value="600" options={[['400', 'Regular'], ['500', 'Medium'], ['600', 'Semibold'], ['700', 'Bold']].map(([v, l]) => ({ value: v, label: l }))} onChange={() => {}} />
          <NumberField value={15} onChange={() => {}} width={72} tip="Font size" icon="a-large-small" />
        </Row>
        <Row>
          <NumberField icon="text-cursor" value={22} onChange={() => {}} tip="Line height" />
          <NumberField icon="space" value={-0.2} precision={2} step={0.1} onChange={() => {}} tip="Letter spacing" />
        </Row>
        <Row>
          <Segmented value="left" onChange={() => {}} options={[{ value: 'left', icon: 'align-left', tip: 'Left' }, { value: 'center', icon: 'align-center', tip: 'Center' }, { value: 'right', icon: 'align-right', tip: 'Right' }, { value: 'justify', icon: 'align-justify', tip: 'Justify' }]} />
          <Segmented value={null} onChange={() => {}} options={[{ value: 'u', icon: 'underline', tip: 'Underline' }, { value: 's', icon: 'strikethrough', tip: 'Strikethrough' }, { value: 'c', icon: 'case-upper', tip: 'Uppercase' }]} />
        </Row>
      </Section>
      <Section title="Instance" actions={<Button icon="component" tip="Go to main component" />}>
        <Row label="Variant">
          <Select value="primary" options={['primary', 'secondary', 'ghost'].map((v) => ({ value: v, label: v[0].toUpperCase() + v.slice(1) }))} onChange={() => {}} />
        </Row>
        <Row label="Size">
          <Segmented full value="md" onChange={() => {}} options={[{ value: 'sm', label: 'sm' }, { value: 'md', label: 'md' }, { value: 'lg', label: 'lg' }]} />
        </Row>
        <Row label="Label">
          <TextField value="Send money" onChange={() => {}} />
        </Row>
        <Row label="Icon">
          <Switch checked onChange={() => {}} />
        </Row>
        <Row label="Radius">
          <NumberField value={12} token="radius.lg" onChange={() => {}} onDetach={() => {}} icon="square-round-corner" />
        </Row>
      </Section>
      <Section title="Buttons">
        <Row>
          <Button variant="primary" icon="download">Export</Button>
          <Button variant="secondary" icon="play">Run code</Button>
          <Button icon="share-2" tip="Share" />
          <Button icon="sun" tip="Light" active />
        </Row>
      </Section>
    </div>
  );
}

function PopoverDemos() {
  const [solid, setSolid] = useState<UiPaint>({ type: 'solid', color: '#5B5BD6' });
  const [grad, setGrad] = useState<UiPaint>({ type: 'linear', angle: 135, stops: [{ pos: 0, color: '#FF5A1F' }, { pos: 0.55, color: '#E54666' }, { pos: 1, color: '#5B5BD6' }] });
  return (
    <div class="g-col">
      <div class="g-pop">
        <PaintPicker paint={solid} onChange={(p) => setSolid(p)} tokens={TOKENS} docColors={DOC} resolve={resolve} onClose={() => {}} />
      </div>
      <div class="g-pop">
        <PaintPicker paint={grad} onChange={(p) => setGrad(p)} tokens={TOKENS} docColors={DOC} resolve={resolve} onClose={() => {}} />
      </div>
    </div>
  );
}

function MenuDemos() {
  return (
    <div class="g-col">
      <div class="g-pop g-menu">
        <MenuList
          autofocus={false}
          onDone={() => {}}
          items={[
            { heading: 'Selection' },
            { label: 'Copy', shortcut: 'mod+c' },
            { label: 'Copy as code', submenu: [{ label: 'HTML' }, { label: 'React' }, { label: 'SwiftUI' }] },
            { label: 'Paste to replace', shortcut: 'shift+mod+r', disabled: true },
            { separator: true },
            { label: 'Frame selection', shortcut: 'mod+alt+g' },
            { label: 'Add auto layout', shortcut: 'shift+a' },
            { label: 'Create component', icon: 'component', tone: 'component', shortcut: 'mod+alt+k' },
            { separator: true },
            { label: 'Show checks', checked: true },
            { label: 'Pixel grid', checked: false },
            { separator: true },
            { label: 'Delete', danger: true, shortcut: 'delete' },
          ]}
        />
      </div>
      <div class="g-pop g-menu">
        <OptionList
          value="iphone"
          searchable
          onPick={() => {}}
          options={[
            { value: 'iphone', label: 'iPhone', hint: '393 × 852', icon: 'smartphone', group: 'Phone' },
            { value: 'iphone-se', label: 'iPhone SE', hint: '375 × 667', icon: 'smartphone', group: 'Phone' },
            { value: 'iphone-max', label: 'iPhone Max', hint: '430 × 932', icon: 'smartphone', group: 'Phone' },
            { value: 'android', label: 'Android', hint: '412 × 915', icon: 'smartphone', group: 'Phone' },
            { value: 'ipad', label: 'iPad', hint: '820 × 1180', icon: 'app-window', group: 'Tablet' },
            { value: 'laptop', label: 'Laptop', hint: '1280 × 832', icon: 'monitor', group: 'Desktop' },
            { value: 'desktop', label: 'Desktop', hint: '1440 × 1024', icon: 'monitor', group: 'Desktop' },
            { value: 'web', label: 'Web page', hint: '1440 × hug', icon: 'app-window', group: 'Desktop' },
          ]}
        />
      </div>
      <div class="g-static">
        <div class="up-tip" data-ready="1" style={{ position: 'static' }}>
          <span>Rectangle</span>
          <Kbd keys="r" tone="inverse" />
        </div>
        <div class="up-toast kind-success" style={{ animation: 'none' }}>
          <Icon name="circle-check" size={16} class="up-toast-icon" />
          <span class="up-toast-msg">Exported Home to export/home</span>
          <button type="button" class="up-toast-action">Open</button>
        </div>
      </div>
    </div>
  );
}

registerPaletteSource('demo', () => [
  { id: 'a1', group: 'Actions', label: 'Export selection…', icon: 'download', shortcut: 'shift+mod+e', run: () => {} },
  { id: 'a2', group: 'Actions', label: 'Add auto layout', icon: 'rows-3', shortcut: 'shift+a', run: () => {} },
  { id: 'a3', group: 'Actions', label: 'Create component', icon: 'component', shortcut: 'mod+alt+k', run: () => {} },
  { id: 'a4', group: 'Actions', label: 'Zoom to fit', icon: 'maximize', shortcut: 'shift+1', run: () => {} },
  { id: 'a5', group: 'Actions', label: 'Switch to dark mode', icon: 'moon', run: () => {} },
  { id: 'a6', group: 'Actions', label: 'Run checks', icon: 'scan', run: () => {} },
  ...LAYERS.map((l) => ({ id: `l-${l.key}`, group: 'Layers', label: l.label, icon: l.icon, tone: l.tone === 'component' ? ('component' as const) : undefined, hint: `Home / page / ${l.label}`, run: () => {} })),
  { id: 'p1', group: 'Pages', label: 'Mobile', icon: 'file', run: () => {} },
  { id: 'p2', group: 'Pages', label: 'Desktop', icon: 'file', run: () => {} },
]);

function Gallery() {
  return (
    <div class="g-root">
      <header class="g-head">
        <Mark size={20} />
        <span class="g-title">Underpaint UI</span>
        <span class="g-sub">controls, light and dark</span>
        <div class="g-head-right">
          <Button icon="command" tip="Command palette" kbd="mod+k" onClick={() => openPalette()}>Commands</Button>
          <Button icon="sun" tip="Light" onClick={() => setTheme('light')} />
          <Button icon="moon" tip="Dark" onClick={() => setTheme('dark')} />
        </div>
      </header>
      <div class="g-grid">
        <div class="g-panel g-layers">
          <Tabs value="layers" tabs={[{ value: 'layers', label: 'Layers' }, { value: 'assets', label: 'Assets' }]} onChange={() => {}} trailing={<Button icon="search" tip="Search layers" kbd="mod+f" />} />
          <LayerDemo />
        </div>
        <DesignDemo />
        <TextDemo />
        <PopoverDemos />
        <MenuDemos />
      </div>
      <UiLayer />
    </div>
  );
}

render(<Gallery />, document.getElementById('app')!);
