import { store, keyOf, sameRef, nodeRect, unionRect, type Point } from '../state/store';
import type { RNode, Op, Tool, AstNode } from '../state/types';
import type { CanvasView } from './view';
import type { Interaction } from './interact';
import { printNode, dedent } from '../state/print';
import { insertAt, idsOf, newIds, uniqueName, containerAt } from './create';
import { fmtNum } from './overlay';
import { invert, apply, type Mat } from './geom';
import { addAssetSource } from './assets';
import { save as saveServed } from '../state/live';
import { saveLocal, download } from '../state/local';

const TOOL_KEYS: Record<string, Tool> = { v: 'move', h: 'hand', f: 'frame', a: 'frame', r: 'rect', o: 'ellipse', l: 'line', t: 'text', p: 'pen' };

let seq = 0;
const localImages = new Map<string, Uint8Array>();

const ASSET = 'underpaint:asset:';

function toB64(bytes: Uint8Array): string {
  let s = '';
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(s);
}

function fromB64(b: string): Uint8Array {
  const bin = atob(b);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

export function addLocalImage(src: string, bytes: Uint8Array): void {
  localImages.set(src, bytes);
  store.core.value?.addImage?.(src, bytes);
  if (store.live.peek().mode === 'served') return;
  try {
    localStorage.setItem(ASSET + src, toB64(bytes));
  } catch {
    store.emit('error', { message: `${src} is too large to keep in local storage; download the document with its image` });
  }
}

addAssetSource(async (src) => {
  const hit = localImages.get(src);
  if (hit) return hit;
  try {
    const b = localStorage.getItem(ASSET + src);
    return b ? fromB64(b) : null;
  } catch {
    return null;
  }
});

export function nodeSource(n: RNode): string {
  const info = store.node(n.id, n.sub ?? null) as (Record<string, unknown> & { source?: string; text?: string; ast?: AstNode }) | null;
  if (info) {
    if (typeof info.source === 'string' && info.source.trim()) return dedent(info.source);
    if (info.ast && typeof info.ast === 'object') return printNode(info.ast).replace(/\n$/, '');
    const kids = info.children as unknown;
    const node: AstNode = {
      kind: String(info.kind ?? n.kind),
      name: (info.name as string | null) ?? null,
      content: (info.content as string | null) ?? null,
      props: (info.props as [string, string][]) ?? [],
      children: Array.isArray(kids) && kids.length && typeof kids[0] === 'object' ? (kids as AstNode[]) : [],
    };
    return printNode(node).replace(/\n$/, '');
  }
  return `${n.kind} w=${fmtNum(n.w)} h=${fmtNum(n.h)}`;
}

function setProp(src: string, key: string, value: string): string {
  const lines = src.split('\n');
  const first = lines[0];
  const re = new RegExp(`(\\s)${key}=("(?:[^"\\\\]|\\\\.)*"|\\S+)`);
  lines[0] = re.test(first) ? first.replace(re, `$1${key}=${value}`) : `${first} ${key}=${value}`;
  return lines.join('\n');
}

function stripProps(src: string, keys: string[]): string {
  const lines = src.split('\n');
  for (const k of keys) lines[0] = lines[0].replace(new RegExp(`\\s${k}=("(?:[^"\\\\]|\\\\.)*"|\\S+)`, 'g'), '');
  return lines.join('\n');
}

export class Commands {
  clip = '';
  private pasted = false;

  constructor(private view: CanvasView, private ix: Interaction) {
    document.addEventListener('copy', (e) => this.onCopy(e, false));
    document.addEventListener('cut', (e) => this.onCopy(e, true));
    document.addEventListener('paste', (e) => this.onPaste(e));
    this.view.host.addEventListener('dragover', (e) => {
      if (e.dataTransfer?.types.includes('Files')) e.preventDefault();
    });
    this.view.host.addEventListener('drop', (e) => this.onDrop(e));
    this.register();
  }

  private canvasFocused(): boolean {
    const a = document.activeElement;
    return !a || a === document.body || a === this.view.host;
  }

  private register(): void {
    const A = (id: string, label: string, shortcut: string, run: () => void, group = 'Edit', enabled?: () => boolean) =>
      store.registerAction({ id, label, shortcut, run, group, enabled });
    const hasSel = () => store.selection.value.length > 0;
    A('undo', 'Undo', '\u2318Z', () => store.undo(), 'Edit', () => store.canUndo.value);
    A('redo', 'Redo', '\u21e7\u2318Z', () => store.redo(), 'Edit', () => store.canRedo.value);
    A('copy', 'Copy', '\u2318C', () => this.copy(), 'Edit', hasSel);
    A('cut', 'Cut', '\u2318X', () => this.cut(), 'Edit', hasSel);
    A('paste', 'Paste', '\u2318V', () => this.pasteText(this.clip), 'Edit', () => !!this.clip);
    A('duplicate', 'Duplicate', '\u2318D', () => this.duplicate(), 'Edit', hasSel);
    A('delete', 'Delete', '\u232b', () => this.remove(), 'Edit', hasSel);
    A('select-all', 'Select all', '\u2318A', () => this.selectAll(), 'Edit');
    A('frame-selection', 'Frame selection', '\u2318G', () => this.wrap(false), 'Layer', hasSel);
    A('auto-layout', 'Add auto layout', '\u21e7A', () => this.autoLayout(), 'Layer', hasSel);
    A('create-component', 'Create component', '\u2325\u2318K', () => this.makeComponent(), 'Layer', hasSel);
    A('zoom-fit', 'Zoom to fit', '\u21e71', () => store.fitAll(), 'View');
    A('zoom-selection', 'Zoom to selection', '\u21e72', () => store.fitSelection(), 'View');
    A('zoom-100', 'Zoom to 100%', '\u23180', () => this.zoom100(), 'View');
    A('zoom-in', 'Zoom in', '\u2318+', () => this.zoomStep(1), 'View');
    A('zoom-out', 'Zoom out', '\u2318-', () => this.zoomStep(-1), 'View');
    A('place-image', 'Place image', '\u21e7\u2318K', () => this.pickImage(null), 'Insert');
    A('save', 'Save', '\u2318S', () => this.saveNow(false), 'File');
    A('download', 'Download .up', '\u21e7\u2318S', () => this.saveNow(true), 'File');
    for (const [k, t] of Object.entries(TOOL_KEYS)) if (k !== 'a') A(`tool-${t}`, `Tool: ${t}`, k.toUpperCase(), () => this.ix.setTool(t), 'Tools');
  }

  saveNow(downloadFile: boolean): void {
    if (store.live.peek().mode === 'served' && !downloadFile) {
      void saveServed();
      return;
    }
    saveLocal();
    if (downloadFile || store.live.peek().mode !== 'served') download();
  }

  zoom100(): void {
    const { w, h } = store.canvasSize.value;
    const b = store.selectionBounds.value;
    const v = store.viewport.value;
    const cx = b ? b.x + b.w / 2 : v.x + w / 2 / v.zoom;
    const cy = b ? b.y + b.h / 2 : v.y + h / 2 / v.zoom;
    this.view.animateTo({ x: cx - w / 2, y: cy - h / 2, zoom: 1 });
  }

  zoomStep(dir: number): void {
    const steps = [0.02, 0.05, 0.1, 0.125, 0.25, 0.333, 0.5, 0.667, 1, 1.5, 2, 3, 4, 6, 8, 12, 16, 32, 64, 128, 256];
    const z = store.viewport.value.zoom;
    let t = z;
    if (dir > 0) t = steps.find((s) => s > z * 1.001) ?? 256;
    else t = [...steps].reverse().find((s) => s < z / 1.001) ?? 0.02;
    const { w, h } = store.canvasSize.value;
    const v = store.viewport.value;
    const cx = v.x + w / 2 / v.zoom, cy = v.y + h / 2 / v.zoom;
    this.view.animateTo({ x: cx - w / 2 / t, y: cy - h / 2 / t, zoom: t });
  }

  handleKey(e: KeyboardEvent): boolean {
    const mod = e.metaKey || e.ctrlKey;
    const k = e.key.toLowerCase();
    if (mod && k === 's') {
      this.saveNow(e.shiftKey);
      return true;
    }
    if (this.ix.creator.key(e)) return true;
    if (e.key === 'Escape') {
      if (this.ix.abort()) return true;
      if (store.tool.value !== 'move') {
        this.ix.setTool('move');
        return true;
      }
      const sel = store.selectedNodes.value;
      if (sel.length) {
        const p = store.parentOf(sel[0]);
        if (p && store.parentOf(p)) store.select([p]);
        else store.clearSelection();
        return true;
      }
      return false;
    }
    if (mod && k === 'z') {
      if (e.shiftKey) store.redo();
      else store.undo();
      return true;
    }
    if (mod && k === 'y') {
      store.redo();
      return true;
    }
    if (mod && (k === '=' || k === '+')) {
      this.zoomStep(1);
      return true;
    }
    if (mod && (k === '-' || k === '_')) {
      this.zoomStep(-1);
      return true;
    }
    if ((mod && k === '0') || (e.shiftKey && e.code === 'Digit0')) {
      this.zoom100();
      return true;
    }
    if (e.shiftKey && !mod && e.code === 'Digit1') {
      store.fitAll();
      return true;
    }
    if (e.shiftKey && !mod && e.code === 'Digit2') {
      store.fitSelection();
      return true;
    }
    if (mod && k === 'a') {
      this.selectAll();
      return true;
    }
    if (mod && k === 'd') {
      this.duplicate();
      return true;
    }
    if (mod && e.altKey && (k === 'k' || e.code === 'KeyK')) {
      this.makeComponent();
      return true;
    }
    if (mod && e.shiftKey && (k === 'k' || e.code === 'KeyK')) {
      this.pickImage(null);
      return true;
    }
    if (mod && k === 'g') {
      this.wrap(false);
      return true;
    }
    if (mod && k === 'c') {
      this.copy();
      return false;
    }
    if (mod && k === 'x') {
      this.cut();
      return false;
    }
    if (mod && k === 'v') {
      this.pasted = false;
      setTimeout(() => {
        if (this.pasted) return;
        const nav = navigator.clipboard;
        if (nav?.readText) nav.readText().then((t) => this.pasteText(t || this.clip)).catch(() => this.pasteText(this.clip));
        else this.pasteText(this.clip);
      }, 60);
      return false;
    }
    if (mod) return false;
    if (e.shiftKey && k === 'a') {
      this.autoLayout();
      return true;
    }
    if (e.key === 'Delete' || e.key === 'Backspace') {
      this.remove();
      return true;
    }
    if (e.key.startsWith('Arrow')) {
      const step = e.shiftKey ? 10 : 1;
      const dx = e.key === 'ArrowLeft' ? -step : e.key === 'ArrowRight' ? step : 0;
      const dy = e.key === 'ArrowUp' ? -step : e.key === 'ArrowDown' ? step : 0;
      this.ix.nudge(dx, dy);
      return true;
    }
    if (e.key === 'Enter') {
      const sel = store.selectedNodes.value;
      if (e.shiftKey) {
        const p = sel[0] && store.parentOf(sel[0]);
        if (p) store.select([p]);
        return true;
      }
      if (sel.length === 1 && sel[0].kind === 'text') {
        store.editText(sel[0]);
        return true;
      }
      const kids = sel.flatMap((n) => store.childrenOf(n));
      if (kids.length) store.select(kids);
      return true;
    }
    if (e.key === 'Tab') {
      const sel = store.selectedNodes.value;
      const n = sel[sel.length - 1];
      if (!n) return true;
      const p = store.parentOf(n) ?? null;
      const sibs = store.childrenOf(p);
      const i = sibs.findIndex((s) => sameRef(s, n));
      const j = (i + (e.shiftKey ? -1 : 1) + sibs.length) % sibs.length;
      if (sibs[j]) store.select([sibs[j]]);
      return true;
    }
    if (!e.shiftKey && !e.altKey && TOOL_KEYS[k]) {
      this.ix.setTool(TOOL_KEYS[k]);
      return true;
    }
    return false;
  }

  selectAll(): void {
    const sel = store.selectedNodes.value;
    const p = sel.length ? store.parentOf(sel[0]) ?? null : null;
    store.select(store.childrenOf(p).filter((n) => n.visible && !n.locked));
  }

  remove(): void {
    const items = this.ix.topItems();
    if (!items.length) return;
    const parent = store.parentOf(items[0]);
    store.apply(items.map((n) => ({ op: 'delete', ...(n.sub ? { id: n.id, sub: n.sub } : { id: n.id }) }) as Op));
    if (parent && store.rnode(parent) && store.parentOf(parent)) store.select([parent]);
    else store.clearSelection();
  }

  textOfSelection(): string {
    const items = this.ix.topItems().filter((n) => !n.sub);
    return items.map((n) => nodeSource(n)).join('\n');
  }

  copy(): void {
    const t = this.textOfSelection();
    if (!t) return;
    this.clip = t;
    navigator.clipboard?.writeText(t).catch(() => undefined);
  }

  cut(): void {
    this.copy();
    this.remove();
  }

  private onCopy(e: ClipboardEvent, cut: boolean): void {
    if (!this.canvasFocused() || !store.selection.value.length) return;
    const t = this.textOfSelection();
    if (!t) return;
    e.clipboardData?.setData('text/plain', t);
    e.preventDefault();
    this.clip = t;
    if (cut) this.remove();
  }

  private onPaste(e: ClipboardEvent): void {
    if (!this.canvasFocused()) return;
    this.pasted = true;
    const files = [...(e.clipboardData?.files ?? [])].filter((f) => f.type.startsWith('image/'));
    if (files.length) {
      e.preventDefault();
      const c = this.view.pageViewRect();
      this.insertImageFile(files[0], { x: c.x + c.w / 2, y: c.y + c.h / 2 }, true);
      return;
    }
    const t = e.clipboardData?.getData('text/plain') ?? '';
    if (!t.trim()) return;
    e.preventDefault();
    this.pasteText(t);
  }

  pasteText(text: string): void {
    const src = dedent(text ?? '');
    if (!src.trim()) return;
    const sel = store.selectedNodes.value;
    let parent: RNode | null = null;
    let index = -1;
    if (sel.length === 1) {
      const s = sel[0];
      const isCont = !!s.layout && !s.instance && s.kind !== 'text';
      if (isCont && !(src.split('\n')[0].startsWith(s.kind) && nodeSource(s) === src)) parent = s;
      else {
        parent = store.parentOf(s) ?? null;
        if (parent) index = store.childrenOf(parent).findIndex((c) => sameRef(c, s)) + 1;
      }
    }
    const before = idsOf();
    const pid = parent ? parent.id : store.page.value ?? 0;
    let source = src;
    if (!parent) {
      const roots = store.childrenOf(null);
      const r = unionRect(roots.map(nodeRect));
      const x = r ? Math.round(r.x + r.w + 80) : 0;
      const y = r ? Math.round(r.y) : 0;
      if (/^(screen|frame|free|row|col|grid|stack)\b/.test(source)) source = setProp(setProp(source, 'x', String(x)), 'y', String(y));
    }
    const res = store.apply([{ op: 'insert', parent: pid, index, source } as Op]);
    if (!res.ok && !res.changed.length) return;
    const ids = (res.inserted?.length ? res.inserted : newIds(before)).filter((id) => {
      const n = store.rnode({ id });
      const pn = n ? store.parentOf(n) : undefined;
      return n && (pn == null || pn.id === pid);
    });
    if (ids.length) store.select(ids.map((id) => ({ id })));
  }

  duplicate(): void {
    const items = this.ix.topItems().filter((n) => !n.sub);
    if (!items.length) return;
    const merge = `dup-${++seq}`;
    const created: number[] = [];
    for (const n of items) {
      const parent = store.parentOf(n) ?? null;
      const sibs = store.childrenOf(parent);
      const index = parent ? sibs.findIndex((s) => sameRef(s, n)) + 1 : -1;
      let source = nodeSource(n);
      if (!parent) {
        const pos = this.ix.localPos(n, null);
        source = setProp(setProp(source, 'x', fmtNum(Math.round(pos.x + n.w + 80))), 'y', fmtNum(Math.round(pos.y)));
        const nm = n.name ? uniqueName(n.name.replace(/\d+$/, '')) : null;
        if (nm) {
          const first = source.split('\n')[0].split(' ');
          if (first[1] === n.name) first[1] = nm;
          source = [first.join(' '), ...source.split('\n').slice(1)].join('\n');
        }
      }
      const before = idsOf();
      const res = store.apply([{ op: 'insert', parent: parent ? parent.id : store.page.value ?? 0, index, source } as Op], { merge });
      const ids = (res.inserted?.length ? res.inserted : newIds(before)).filter((id) => {
        const n = store.rnode({ id });
        return !!n && (store.parentOf(n)?.id ?? null) === (parent ? parent.id : null);
      });
      created.push(...ids);
    }
    if (created.length) store.select(created.map((id) => ({ id })));
  }

  private orderedItems(): RNode[] {
    const items = this.ix.topItems().filter((n) => !n.sub);
    if (!items.length) return [];
    const p0 = store.parentOf(items[0]) ?? null;
    const same = items.filter((n) => (store.parentOf(n) ?? null)?.id === p0?.id);
    const sibs = store.childrenOf(p0);
    return same.sort((a, b) => sibs.findIndex((s) => sameRef(s, a)) - sibs.findIndex((s) => sameRef(s, b)));
  }

  wrap(auto: boolean, dirHint?: 'row' | 'col'): void {
    const items = this.orderedItems();
    if (!items.length) return;
    const parent = store.parentOf(items[0]) ?? null;
    const sibs = store.childrenOf(parent);
    const index = parent ? sibs.findIndex((s) => sameRef(s, items[0])) : -1;
    const pf = store.flow(parent);
    const pAuto = !!parent && (pf === 'row' || pf === 'col') && !items.some((n) => store.placedFree(n));
    const b = unionRect(items.map(nodeRect))!;
    const merge = `wrap-${++seq}`;
    let dir: 'row' | 'col' = dirHint ?? 'col';
    let gap = 0;
    let ordered = items;
    if (auto) {
      const rs = items.map(nodeRect);
      const spanX = rs.reduce((a, r) => a + r.w, 0), spanY = rs.reduce((a, r) => a + r.h, 0);
      if (!dirHint) dir = b.w - spanX > b.h - spanY || (items.length > 1 && Math.abs(b.w - spanX) < Math.abs(b.h - spanY)) ? 'row' : 'col';
      ordered = [...items].sort((a, c) => (dir === 'row' ? nodeRect(a).x - nodeRect(c).x : nodeRect(a).y - nodeRect(c).y));
      if (ordered.length > 1) {
        let total = 0;
        for (let i = 1; i < ordered.length; i++) {
          const pr = nodeRect(ordered[i - 1]), cr = nodeRect(ordered[i]);
          total += dir === 'row' ? cr.x - (pr.x + pr.w) : cr.y - (pr.y + pr.h);
        }
        gap = Math.max(0, Math.round(total / (ordered.length - 1)));
      }
    }
    const props: string[] = [];
    let kind = auto ? dir : 'free';
    if (auto) props.push(`gap=${gap}`);
    let lx = b.x, ly = b.y;
    if (parent) [lx, ly] = apply(invert(parent.m as Mat), b.x, b.y);
    lx = Math.round(lx);
    ly = Math.round(ly);
    if (!pAuto) {
      props.push(`x=${fmtNum(lx)}`, `y=${fmtNum(ly)}`);
      if (!auto) props.push(`w=${fmtNum(Math.round(b.w))}`, `h=${fmtNum(Math.round(b.h))}`);
    } else if (!auto) {
      kind = pf === 'row' ? 'row' : 'col';
      props.push(`gap=${fmtNum(parent?.layout?.gap ?? 0)}`);
    }
    const name = uniqueName(auto ? 'Auto' : 'Frame');
    const before = idsOf();
    const res = store.apply([{ op: 'insert', parent: parent ? parent.id : store.page.value ?? 0, index, source: `${kind} ${name} ${props.join(' ')}` } as Op], { merge });
    const wid = (res.inserted?.length ? res.inserted : newIds(before))[0];
    if (wid == null) return;
    const ops: Op[] = [];
    ordered.forEach((n, i) => {
      ops.push({ op: 'move', id: n.id, parent: wid, index: i });
      if (!auto && !pAuto) {
        const lp = this.ix.localPos(n, parent);
        ops.push({ op: 'set', id: n.id, props: { x: fmtNum(Math.round(lp.x - lx)), y: fmtNum(Math.round(lp.y - ly)) } });
      }
      if (auto) ops.push({ op: 'set', id: n.id, props: { x: null, y: null } });
    });
    store.apply(ops, { merge });
    store.select([{ id: wid }]);
  }

  autoLayout(): void {
    const sel = store.selectedNodes.value;
    if (sel.length === 1) {
      const n = sel[0];
      const kids = store.childrenOf(n);
      if (store.flow(n) === 'free') {
        const rs = kids.map(nodeRect);
        const b = unionRect(rs);
        let dir: 'row' | 'col' = 'col';
        if (b && rs.length > 1) {
          const spanX = rs.reduce((a, r) => a + r.w, 0), spanY = rs.reduce((a, r) => a + r.h, 0);
          dir = b.w - spanX > b.h - spanY ? 'row' : 'col';
        }
        const ordered = [...kids].sort((a, c) => (dir === 'row' ? nodeRect(a).x - nodeRect(c).x : nodeRect(a).y - nodeRect(c).y));
        let gap = 0;
        if (ordered.length > 1) {
          let total = 0;
          for (let i = 1; i < ordered.length; i++) {
            const pr = nodeRect(ordered[i - 1]), cr = nodeRect(ordered[i]);
            total += dir === 'row' ? cr.x - (pr.x + pr.w) : cr.y - (pr.y + pr.h);
          }
          gap = Math.max(0, Math.round(total / (ordered.length - 1)));
        }
        const nr = nodeRect(n);
        const pad = b ? Math.max(0, Math.round(Math.min(b.x - nr.x, b.y - nr.y))) : 0;
        const merge = `al-${++seq}`;
        const ops: Op[] = [{ op: 'set', id: n.id, props: { layout: dir, gap: String(gap), pad: String(pad) } }];
        ordered.forEach((c, i) => {
          ops.push({ op: 'move', id: c.id, parent: n.id, index: i });
          ops.push({ op: 'set', id: c.id, props: { x: null, y: null } });
        });
        store.apply(ops, { merge });
        return;
      }
    }
    this.wrap(true);
  }

  makeComponent(): void {
    const items = this.ix.topItems().filter((n) => !n.sub);
    if (items.length !== 1) return;
    const n = items[0];
    const base = (n.name ?? n.kind).replace(/[^A-Za-z0-9]/g, '');
    const name = uniqueName(base.charAt(0).toUpperCase() + base.slice(1) || 'Component');
    store.apply([{ op: 'component.create', id: n.id, name }]);
  }

  pickImage(at: Point | null): void {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = 'image/png,image/jpeg,image/webp';
    input.onchange = () => {
      const f = input.files?.[0];
      if (!f) return;
      const c = this.view.pageViewRect();
      this.insertImageFile(f, at ?? { x: c.x + c.w / 2, y: c.y + c.h / 2 }, !at);
      this.ix.setTool('move');
    };
    input.click();
  }

  private onDrop(e: DragEvent): void {
    const files = [...(e.dataTransfer?.files ?? [])].filter((f) => f.type.startsWith('image/'));
    if (!files.length) return;
    e.preventDefault();
    const r = this.view.host.getBoundingClientRect();
    const p = store.toPage({ x: e.clientX - r.left, y: e.clientY - r.top });
    files.forEach((f, i) => this.insertImageFile(f, { x: p.x + i * 24, y: p.y + i * 24 }, true));
  }

  async insertImageFile(f: File, p: Point, center: boolean): Promise<void> {
    const bytes = new Uint8Array(await f.arrayBuffer());
    const bmp = await createImageBitmap(new Blob([bytes as BlobPart], { type: f.type }));
    const clean = f.name.replace(/[^A-Za-z0-9._-]/g, '-').toLowerCase() || 'image.png';
    const src = await this.storeAsset(clean, bytes);
    addLocalImage(src, bytes);
    let w = bmp.width, h = bmp.height;
    const cont = containerAt(p);
    const maxW = cont ? Math.max(40, cont.w * 0.8) : 800;
    if (w > maxW) {
      h = Math.round((h * maxW) / w);
      w = Math.round(maxW);
    }
    insertAt(p, 'image', null, src, [['alt', '']], { w, h }, { center });
  }

  private async storeAsset(name: string, bytes: Uint8Array): Promise<string> {
    if (store.live.value.mode === 'served') {
      try {
        const path = `images/${name}`;
        const res = await fetch(`/api/asset?path=${encodeURIComponent(path)}`, { method: 'PUT', body: bytes as BodyInit });
        if (res.ok) return path;
      } catch {
        return name;
      }
    }
    return name;
  }
}

export { stripProps, keyOf, containerAt };
