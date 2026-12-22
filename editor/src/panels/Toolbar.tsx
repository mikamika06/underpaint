import { useRef, useState } from 'preact/hooks';
import { store } from '../state/store';
import { Icon, Menu, type IconName, type MenuItem } from '../ui';
import { setTool } from './actions';
import './toolbar.css';

interface ToolDef {
  id: string;
  label: string;
  icon: IconName;
  key: string;
}

const MOVE: ToolDef[] = [
  { id: 'move', label: 'Move', icon: 'mouse-pointer-2', key: 'V' },
  { id: 'hand', label: 'Hand', icon: 'hand', key: 'H' },
];

const SHAPES: ToolDef[] = [
  { id: 'rect', label: 'Rectangle', icon: 'square', key: 'R' },
  { id: 'ellipse', label: 'Ellipse', icon: 'circle', key: 'O' },
  { id: 'line', label: 'Line', icon: 'slash', key: 'L' },
  { id: 'image', label: 'Image', icon: 'image', key: 'shift+mod+k' },
];

const SINGLE: ToolDef[] = [
  { id: 'frame', label: 'Frame', icon: 'frame', key: 'F' },
  { id: 'pen', label: 'Pen', icon: 'pen-tool', key: 'P' },
  { id: 'text', label: 'Text', icon: 'type', key: 'T' },
];

function pick(t: ToolDef): void {
  if (t.id === 'image' && store.runAction('place-image')) return;
  setTool(t.id);
}

function Group({ tools, last, onLast }: { tools: ToolDef[]; last: string; onLast: (id: string) => void }) {
  const cur = store.tool.value;
  const on = tools.find((t) => t.id === cur);
  const shown = on ?? tools.find((t) => t.id === last) ?? tools[0];
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  const items: MenuItem[] = tools.map((t) => ({
    label: t.label,
    icon: t.icon,
    shortcut: t.key,
    checked: t.id === cur,
    run: () => {
      onLast(t.id);
      pick(t);
    },
  }));
  return (
    <div ref={ref} class={`up-tool-group ${on ? 'is-on' : ''}`}>
      <button type="button" class={`up-tool ${on ? 'is-on' : ''}`} aria-pressed={!!on} aria-label={shown.label} data-tip={shown.label} data-kbd={shown.key} onClick={() => pick(shown)}>
        <Icon name={shown.icon} size={16} />
      </button>
      <button type="button" class={`up-tool-more ${open ? 'is-open' : ''}`} aria-label={`More ${shown.label.toLowerCase()} tools`} aria-haspopup="menu" onClick={() => setOpen(!open)}>
        <Icon name="chevron-up" size={10} />
      </button>
      <Menu open={open} anchor={ref.current} items={items} onClose={() => setOpen(false)} placement="top-start" minWidth={180} />
    </div>
  );
}

export function Toolbar() {
  const cur = store.tool.value;
  const [lastMove, setLastMove] = useState('move');
  const [lastShape, setLastShape] = useState('rect');
  return (
    <div class="up-toolbar" role="toolbar" aria-label="Tools" data-panel="toolbar">
      <Group tools={MOVE} last={lastMove} onLast={setLastMove} />
      {SINGLE.slice(0, 1).map((t) => (
        <button type="button" class={`up-tool ${cur === t.id ? 'is-on' : ''}`} aria-pressed={cur === t.id} aria-label={t.label} data-tip={t.label} data-kbd={t.key} onClick={() => pick(t)}>
          <Icon name={t.icon} size={16} />
        </button>
      ))}
      <Group tools={SHAPES} last={lastShape} onLast={setLastShape} />
      {SINGLE.slice(1).map((t) => (
        <button type="button" class={`up-tool ${cur === t.id ? 'is-on' : ''}`} aria-pressed={cur === t.id} aria-label={t.label} data-tip={t.label} data-kbd={t.key} onClick={() => pick(t)}>
          <Icon name={t.icon} size={16} />
        </button>
      ))}
    </div>
  );
}
