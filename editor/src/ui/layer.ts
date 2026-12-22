export type Side = 'top' | 'bottom' | 'left' | 'right';
export type Align = 'start' | 'center' | 'end';
export type Placement = `${Side}` | `${Side}-${Align}`;

export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

let root: HTMLElement | null = null;

export function layerRoot(): HTMLElement {
  if (root && root.isConnected) return root;
  root = document.getElementById('up-layer');
  if (!root) {
    root = document.createElement('div');
    root.id = 'up-layer';
    document.body.appendChild(root);
  }
  return root;
}

export function boxOf(el: Element | null | undefined): Box | null {
  if (!el) return null;
  const r = el.getBoundingClientRect();
  return { x: r.left, y: r.top, w: r.width, h: r.height };
}

const OPP: Record<Side, Side> = { top: 'bottom', bottom: 'top', left: 'right', right: 'left' };

export function place(anchor: Box, size: { w: number; h: number }, placement: Placement, offset = 6, margin = 8): { x: number; y: number; side: Side } {
  const vw = window.innerWidth;
  const vh = window.innerHeight;
  const [s0, a0] = placement.split('-') as [Side, Align | undefined];
  const align: Align = a0 ?? 'center';
  const fits = (s: Side) => {
    if (s === 'bottom') return anchor.y + anchor.h + offset + size.h <= vh - margin;
    if (s === 'top') return anchor.y - offset - size.h >= margin;
    if (s === 'right') return anchor.x + anchor.w + offset + size.w <= vw - margin;
    return anchor.x - offset - size.w >= margin;
  };
  let side = s0;
  if (!fits(side) && fits(OPP[side])) side = OPP[side];
  let x = 0;
  let y = 0;
  if (side === 'bottom' || side === 'top') {
    y = side === 'bottom' ? anchor.y + anchor.h + offset : anchor.y - offset - size.h;
    x = align === 'start' ? anchor.x : align === 'end' ? anchor.x + anchor.w - size.w : anchor.x + anchor.w / 2 - size.w / 2;
  } else {
    x = side === 'right' ? anchor.x + anchor.w + offset : anchor.x - offset - size.w;
    y = align === 'start' ? anchor.y : align === 'end' ? anchor.y + anchor.h - size.h : anchor.y + anchor.h / 2 - size.h / 2;
  }
  x = Math.max(margin, Math.min(x, vw - margin - size.w));
  y = Math.max(margin, Math.min(y, vh - margin - size.h));
  return { x: Math.round(x), y: Math.round(y), side };
}

interface StackEntry {
  el: () => HTMLElement | null;
  anchor: () => Element | null;
  close: () => void;
}

const stack: StackEntry[] = [];

export function pushLayer(e: StackEntry): () => void {
  stack.push(e);
  return () => {
    const i = stack.indexOf(e);
    if (i >= 0) stack.splice(i, 1);
  };
}

export function topLayer(): StackEntry | undefined {
  return stack[stack.length - 1];
}

export function layerCount(): number {
  return stack.length;
}

function onPointerDown(ev: PointerEvent) {
  if (!stack.length) return;
  const t = ev.target as Node;
  let keep = -1;
  for (let i = stack.length - 1; i >= 0; i--) {
    const el = stack[i].el();
    const an = stack[i].anchor();
    if ((el && el.contains(t)) || (an && an.contains(t))) {
      keep = i;
      break;
    }
  }
  const doomed = stack.slice(keep + 1);
  for (let i = doomed.length - 1; i >= 0; i--) {
    const an = doomed[i].anchor();
    if (an && an.contains(t)) continue;
    doomed[i].close();
  }
}

function onKey(ev: KeyboardEvent) {
  if (ev.key !== 'Escape' || !stack.length) return;
  ev.preventDefault();
  ev.stopPropagation();
  stack[stack.length - 1].close();
}

if (typeof document !== 'undefined') {
  document.addEventListener('pointerdown', onPointerDown, true);
  document.addEventListener('keydown', onKey, true);
}
