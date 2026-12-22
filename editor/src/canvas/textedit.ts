import { effect } from '@preact/signals';
import { store, keyOf, type Ref } from '../state/store';
import type { RNode } from '../state/types';
import { apply, rotationOf, type Mat } from './geom';
import type { CanvasView } from './view';
import { BLUE } from './overlay';

let seq = 0;

const FAMILIES: Record<string, string> = {
  inter: 'Inter',
  geist: 'Geist',
  manrope: 'Manrope',
  'plus-jakarta-sans': 'Plus Jakarta Sans',
  'dm-sans': 'DM Sans',
  'space-grotesk': 'Space Grotesk',
  'instrument-serif': 'Instrument Serif',
  fraunces: 'Fraunces',
  newsreader: 'Newsreader',
  'jetbrains-mono': 'JetBrains Mono',
  'geist-mono': 'Geist Mono',
};

export function parseFontKey(key: string): { family: string; weight: number; axes: Record<string, number>; italic: boolean } {
  const [fam, rest] = key.split('@');
  const axes: Record<string, number> = {};
  for (const part of (rest ?? '').split(',')) {
    const [k, v] = part.split('=');
    if (k && v != null) axes[k.trim()] = parseFloat(v);
  }
  const f = fam.trim().toLowerCase();
  const family = FAMILIES[f] ?? FAMILIES[f.replace(/\s+/g, '-')] ?? fam;
  return { family, weight: axes.wght ?? 400, axes, italic: (axes.ital ?? 0) > 0 || /italic/i.test(fam) };
}

function propOf(props: [string, string][] | undefined, k: string): string | undefined {
  if (!props) return undefined;
  for (let i = props.length - 1; i >= 0; i--) if (props[i][0] === k) return props[i][1];
  return undefined;
}

export class TextEditor {
  el: HTMLTextAreaElement | null = null;
  ref: Ref | null = null;
  private merge = '';
  private initial = '';
  private stop: (() => void) | null = null;
  private applied = false;

  constructor(private view: CanvasView) {}

  get active(): boolean {
    return !!this.el;
  }

  open(r: Ref): void {
    this.close(true);
    const n = store.rnode(r);
    if (!n || n.kind !== 'text') return;
    const info = store.node(n.id, n.sub ?? null);
    const value = String(info?.content ?? '').replace(/\\n/g, '\n');
    const ta = document.createElement('textarea');
    ta.className = 'up-text-editor';
    ta.spellcheck = false;
    ta.value = value;
    ta.setAttribute('autocomplete', 'off');
    ta.setAttribute('autocorrect', 'off');
    ta.setAttribute('autocapitalize', 'off');
    Object.assign(ta.style, {
      position: 'absolute', margin: '0', padding: '0', border: '0', outline: 'none', background: 'transparent',
      resize: 'none', overflow: 'hidden', zIndex: '5', transformOrigin: '0 0', whiteSpace: 'pre', boxSizing: 'content-box',
      caretColor: BLUE, minWidth: '1px', fontKerning: 'normal', fontFeatureSettings: '"calt", "kern"',
    } as Partial<CSSStyleDeclaration>);
    this.view.host.appendChild(ta);
    this.el = ta;
    this.ref = { id: n.id, sub: n.sub ?? null };
    this.merge = `text-${++seq}`;
    this.initial = value;
    this.applied = false;
    this.view.hidden.add(keyOf(n));
    store.editingText.value = { id: n.id, sub: n.sub ?? null };
    store.select([n]);
    this.position();
    ta.addEventListener('input', () => this.input());
    ta.addEventListener('keydown', (e) => {
      e.stopPropagation();
      if (e.key === 'Escape' || (e.key === 'Enter' && (e.metaKey || e.ctrlKey))) {
        e.preventDefault();
        this.close(true);
        this.view.host.focus({ preventScroll: true });
      }
    });
    ta.addEventListener('blur', () => setTimeout(() => {
      if (this.el === ta && document.activeElement !== ta) this.close(true);
    }, 0));
    ta.addEventListener('pointerdown', (e) => e.stopPropagation());
    ta.addEventListener('wheel', (e) => e.stopPropagation(), { passive: true });
    this.stop = effect(() => {
      store.viewport.value;
      store.tree.value;
      queueMicrotask(() => this.position());
    });
    this.view.request();
    requestAnimationFrame(() => {
      ta.focus({ preventScroll: true });
      ta.select();
    });
  }

  private input(): void {
    if (!this.el || !this.ref) return;
    const v = this.el.value;
    const ref = this.ref.sub ? { id: this.ref.id, sub: this.ref.sub } : { id: this.ref.id };
    store.apply([{ op: 'text', ...ref, value: v }], { merge: this.merge });
    this.applied = true;
    this.position();
  }

  position(): void {
    const ta = this.el;
    if (!ta || !this.ref) return;
    const n = store.rnode(this.ref);
    if (!n) {
      this.close(false);
      return;
    }
    const info = store.node(n.id, n.sub ?? null);
    const z = store.viewport.value.zoom;
    const run = n.text?.runs[0];
    const props = info?.props;
    const sizeP = parseFloat(propOf(props, 'size') ?? '');
    const size = run?.size ?? (Number.isFinite(sizeP) ? sizeP : 16);
    const font = run ? parseFontKey(run.font) : { family: 'Inter', weight: 400, axes: {} as Record<string, number>, italic: false };
    const lhP = propOf(props, 'lh');
    let lh = lhP ? parseFloat(lhP) : NaN;
    if (Number.isFinite(lh) && lh < 4) lh = lh * size;
    if (!Number.isFinite(lh)) lh = this.lineHeightOf(n) ?? Math.round(size * 1.2);
    const tracking = parseFloat(propOf(props, 'tracking') ?? '0') || 0;
    const align = propOf(props, 'align') ?? 'left';
    const kase = propOf(props, 'case');
    const color = run?.c ?? '#000000';
    const fixedW = !!propOf(props, 'w') && propOf(props, 'w') !== 'hug';
    const m = n.m as Mat;
    const [ox, oy] = apply(m, 0, 0);
    const s = store.toScreen({ x: ox, y: oy });
    const rot = rotationOf(m);
    const ctx = this.view.octx;
    const fontCss = `${font.italic ? 'italic ' : ''}${font.weight} ${size}px "${font.family}"`;
    ctx.font = fontCss;
    const mt = ctx.measureText('Hg');
    const asc = mt.fontBoundingBoxAscent || size * 0.96875;
    const desc = mt.fontBoundingBoxDescent || size * 0.2421875;
    const cssBase = (lh - (asc + desc)) / 2 + asc;
    const glyphBase = run && run.glyphs.length ? run.glyphs[0][2] : Math.floor((lh - (asc + desc)) / 2) + asc;
    const shift = glyphBase - cssBase;
    const vars = Object.entries(font.axes).filter(([k]) => k !== 'wght' && k !== 'ital').map(([k, v]) => `"${k}" ${v}`).join(', ');
    Object.assign(ta.style, {
      left: `${s.x}px`,
      top: `${s.y}px`,
      width: `${n.w}px`,
      height: `${Math.max(n.h, lh)}px`,
      transform: `rotate(${rot}deg) scale(${z}) translate(0, ${shift}px)`,
      font: fontCss,
      fontVariationSettings: vars || 'normal',
      lineHeight: `${lh}px`,
      letterSpacing: `${tracking}px`,
      textAlign: align === 'justify' ? 'justify' : align,
      textTransform: kase === 'upper' ? 'uppercase' : kase === 'lower' ? 'lowercase' : kase === 'title' ? 'capitalize' : 'none',
      color,
      whiteSpace: fixedW ? 'pre-wrap' : 'pre',
    } as Partial<CSSStyleDeclaration>);
    if (!fixedW) {
      ta.style.width = '1px';
      ta.style.width = `${Math.max(n.w, ta.scrollWidth + 2)}px`;
    }
  }

  private lineHeightOf(n: RNode): number | null {
    const ys = new Set<number>();
    for (const r of n.text?.runs ?? []) for (const g of r.glyphs) ys.add(Math.round(g[2] * 100) / 100);
    const arr = [...ys].sort((a, b) => a - b);
    if (arr.length >= 2) return arr[1] - arr[0];
    return null;
  }

  close(commit: boolean): void {
    const ta = this.el;
    if (!ta) return;
    const ref = this.ref!;
    this.el = null;
    this.ref = null;
    this.stop?.();
    this.stop = null;
    if (!commit && this.applied) store.undo();
    else if (commit && ta.value !== this.initial && !this.applied) {
      const r = ref.sub ? { id: ref.id, sub: ref.sub } : { id: ref.id };
      store.apply([{ op: 'text', ...r, value: ta.value }], { merge: this.merge });
    }
    ta.remove();
    this.view.hidden.delete(keyOf(ref));
    store.editingText.value = null;
    this.view.request();
  }
}
