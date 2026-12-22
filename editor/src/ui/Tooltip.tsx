import { signal } from '@preact/signals';
import { useLayoutEffect, useRef, useState } from 'preact/hooks';
import { place, boxOf, type Placement, type Box } from './layer';
import { Kbd } from './Kbd';
import './tooltip.css';

interface TipState {
  text: string;
  kbd: string | null;
  anchor: Box;
  placement: Placement;
}

const tip = signal<TipState | null>(null);
let timer = 0;
let warmUntil = 0;
let current: Element | null = null;

function show(el: Element) {
  const text = el.getAttribute('data-tip');
  if (!text) return;
  const a = boxOf(el);
  if (!a) return;
  tip.value = {
    text,
    kbd: el.getAttribute('data-kbd'),
    anchor: a,
    placement: (el.getAttribute('data-tip-side') as Placement) || 'bottom',
  };
}

function hide() {
  clearTimeout(timer);
  if (tip.value) warmUntil = performance.now() + 800;
  tip.value = null;
  current = null;
}

function onOver(e: PointerEvent) {
  if (e.pointerType === 'touch') return;
  const el = (e.target as Element).closest?.('[data-tip]');
  if (el === current) return;
  clearTimeout(timer);
  if (!el) {
    if (tip.value) hide();
    return;
  }
  current = el;
  const warm = tip.value != null || performance.now() < warmUntil;
  if (tip.value) tip.value = null;
  timer = window.setTimeout(() => {
    if (current === el && el.isConnected) show(el);
  }, warm ? 0 : 500);
}

if (typeof document !== 'undefined') {
  document.addEventListener('pointerover', onOver, true);
  document.addEventListener('pointerdown', () => hide(), true);
  document.addEventListener('keydown', () => hide(), true);
  document.addEventListener('wheel', () => hide(), { capture: true, passive: true });
  window.addEventListener('blur', () => hide());
}

export function TooltipHost() {
  const t = tip.value;
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState<{ x: number; y: number } | null>(null);
  useLayoutEffect(() => {
    if (!t || !ref.current) {
      setPos(null);
      return;
    }
    const r = ref.current.getBoundingClientRect();
    setPos(place(t.anchor, { w: r.width, h: r.height }, t.placement, 6));
  }, [t]);
  if (!t) return null;
  return (
    <div
      ref={ref}
      class="up-tip"
      role="tooltip"
      data-ready={pos ? '1' : '0'}
      style={{ left: `${pos?.x ?? -9999}px`, top: `${pos?.y ?? -9999}px` }}
    >
      <span>{t.text}</span>
      {t.kbd && <Kbd keys={t.kbd} tone="inverse" />}
    </div>
  );
}

export function tipProps(text: string, kbd?: string, side?: Placement): Record<string, string> {
  const o: Record<string, string> = { 'data-tip': text, 'aria-label': text };
  if (kbd) o['data-kbd'] = kbd;
  if (side) o['data-tip-side'] = side;
  return o;
}
