import { store } from '../../state/store';
import type { RNode } from '../../state/types';
import { propOf, type Target } from '../model';

export const CONTAINERS = new Set(['screen', 'frame', 'row', 'col', 'stack', 'grid', 'free']);
export const TEXTY = new Set(['text', 'span']);

export function parentOf(t: Target): RNode | undefined {
  return store.parentOf(t.ref);
}

export function isTop(t: Target): boolean {
  return !!t.rn && t.rn.parent == null && !t.ref.sub;
}

export function parentDir(t: Target): string | null {
  const p = parentOf(t);
  if (!p) return null;
  if (p.layout) return p.layout.dir;
  if (p.kind === 'free') return 'none';
  return null;
}

export function isAbs(t: Target): boolean {
  return propOf(t, 'pos') === 'abs';
}

export function positionable(t: Target): boolean {
  return isTop(t) || isAbs(t) || parentDir(t) === 'none' || parentDir(t) === 'stack';
}

export function inAutoLayout(t: Target): boolean {
  const d = parentDir(t);
  return d != null && d !== 'none' && d !== 'stack' && !isAbs(t);
}

export function relXY(t: Target): { x: number; y: number } {
  const rn = t.rn;
  if (!rn) return { x: 0, y: 0 };
  const p = parentOf(t);
  return { x: rn.m[4] - (p ? p.m[4] : 0), y: rn.m[5] - (p ? p.m[5] : 0) };
}

export function rotationOf(t: Target): number {
  const r = propOf(t, 'rotate');
  if (r != null && !Number.isNaN(parseFloat(r))) return parseFloat(r);
  const m = t.rn?.m;
  if (!m) return 0;
  return Math.round((Math.atan2(m[1], m[0]) * 180) / Math.PI * 100) / 100;
}

export function layoutDir(t: Target): string | null {
  const rn = t.rn;
  if (!rn) return null;
  const lay = propOf(t, 'dir') ?? propOf(t, 'layout');
  if (lay) return lay === 'none' ? 'stack' : lay;
  if (rn.layout) return rn.layout.dir;
  const k = rn.kind;
  if (k === 'row' || k === 'col' || k === 'stack' || k === 'grid') return k;
  if (k === 'free') return 'none';
  if (k === 'screen' || k === 'frame') return 'col';
  return null;
}

export function isContainer(t: Target): boolean {
  return !!t.rn && (CONTAINERS.has(t.rn.kind) || !!t.rn.layout) && !t.rn.instance;
}

export function isInstance(t: Target): boolean {
  return !!t.rn && (!!t.rn.instance || /^[A-Z]/.test(t.rn.kind)) && !t.ref.sub;
}

export function kindOf(t: Target): string {
  return t.info?.kind ?? t.rn?.kind ?? '';
}
